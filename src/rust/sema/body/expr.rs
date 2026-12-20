//! Core expression checking, field projection, and range-value expressions.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::exhaustiveness::check_match_exhaustive;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::token::FloatSuffix;
use crate::rust::types::*;

use super::ast_util::{
    expr_contains_bare_none, expr_contains_let, expr_first_branch_has_bare_none,
    expr_is_closure_like, expr_needs_inference_hint, is_bare_none_path, is_untyped_float_expr,
    is_untyped_int_expr, is_untyped_num_lit, type_expr_has_infer, unify_branch_types,
};
use super::{BodyChecker, LoopCtx};

impl<'a> BodyChecker<'a> {
    pub(super) fn unify_ref_deref_branch(&mut self, t1: TypeId, t2: TypeId) -> Option<TypeId> {
        let (
            TypeKind::Ref {
                mutable: m1,
                inner: i1,
            },
            TypeKind::Ref {
                mutable: m2,
                inner: i2,
            },
        ) = (
            self.sema.types.get(t1).clone(),
            self.sema.types.get(t2).clone(),
        )
        else {
            return None;
        };
        let mut reaches = |src: TypeId, dst: TypeId| -> Option<bool> {
            let dst_dyn_tid = match self.sema.types.get(dst) {
                TypeKind::DynTrait(dt) => Some(TraitId(dt.trait_id as u32)),
                _ => None,
            };
            let mut cur = src;
            let mut can_mut = true;
            for _ in 0..5 {
                if cur == dst
                    || dst_dyn_tid.is_some_and(|tid| self.sema.type_implements_trait(cur, tid))
                {
                    return Some(can_mut);
                }
                let next = if let Some(bi) = self.sema.box_inner_ty(cur) {
                    Some(bi)
                } else if let Some(ri) = self.sema.rc_inner_ty(cur) {
                    can_mut = false;
                    Some(ri)
                } else if self.sema.is_string_ty(cur) {
                    Some(TY_STR)
                } else if let Some(ve) = self.sema.vec_elem_ty(cur) {
                    Some(self.sema.types.intern_slice(ve))
                } else if let TypeKind::Array { elem, .. } = self.sema.types.get(cur) {
                    Some(self.sema.types.intern_slice(*elem))
                } else if let TypeKind::Ref { mutable, inner } = *self.sema.types.get(cur) {
                    can_mut &= mutable;
                    Some(inner)
                } else {
                    self.peek_deref_target_ty(cur)
                };
                match next {
                    Some(n) if n != cur => cur = n,
                    _ => break,
                }
            }
            (cur == dst || dst_dyn_tid.is_some_and(|tid| self.sema.type_implements_trait(cur, tid)))
                .then_some(can_mut)
        };
        if let Some(can_mut) = reaches(i1, i2) {
            return Some(self.sema.types.intern_ref(m1 && m2 && can_mut, i2));
        }
        if let Some(can_mut) = reaches(i2, i1) {
            return Some(self.sema.types.intern_ref(m1 && m2 && can_mut, i1));
        }
        None
    }

    pub(in crate::rust::sema) fn check_expr(
        &mut self,
        expr: &Expr,
        expected: Option<TypeId>,
    ) -> Result<HirExpr, RustError> {
        let span = expr.span;
        match &expr.kind {
            ExprKind::IntLit { value, suffix } => {
                let ty = match suffix {
                    Some(s) => self.sema.int_suffix_to_type(*s),
                    None => expected
                        .filter(|&t| self.sema.types.is_int(t))
                        .unwrap_or(TY_I32),
                };
                Ok(HirExpr {
                    kind: HirExprKind::IntLit(*value as i128),
                    ty,
                    span,
                })
            }
            ExprKind::FloatLit { value, suffix, raw } => {
                let ty = match suffix {
                    Some(FloatSuffix::F32) => TY_F32,
                    Some(FloatSuffix::F64) => TY_F64,
                    None => expected
                        .filter(|&t| self.sema.types.is_float(t))
                        .unwrap_or(TY_F64),
                };
                let fval = if ty == TY_F32 && !raw.is_empty() {
                    raw.parse::<f32>().map(f64::from).unwrap_or(*value)
                } else {
                    *value
                };
                Ok(HirExpr {
                    kind: HirExprKind::FloatLit(fval),
                    ty,
                    span,
                })
            }
            ExprKind::BoolLit(b) => Ok(HirExpr {
                kind: HirExprKind::BoolLit(*b),
                ty: TY_BOOL,
                span,
            }),
            ExprKind::CharLit(c) => Ok(HirExpr {
                kind: HirExprKind::CharLit(*c as u32),
                ty: TY_CHAR,
                span,
            }),
            ExprKind::ByteLit(b) => Ok(HirExpr {
                kind: HirExprKind::IntLit(i128::from(*b)),
                ty: TY_U8,
                span,
            }),
            ExprKind::StrLit(s) => Ok(HirExpr {
                kind: HirExprKind::StrLit(s.clone()),
                ty: TY_STR_REF,
                span,
            }),
            ExprKind::ByteStrLit(b) => {
                let arr_ty = self.sema.types.intern_array(TY_U8, b.len() as u64);
                let ref_ty = self.sema.types.intern_ref(false, arr_ty);
                Ok(HirExpr {
                    kind: HirExprKind::ByteStrLit(b.clone()),
                    ty: ref_ty,
                    span,
                })
            }
            ExprKind::CStrLit(b) => {
                let cstr_ref_ty = self
                    .sema
                    .resolve_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("ffi"),
                            String::from("CStr"),
                        ],
                        self.mod_id,
                        None,
                    )
                    .map(|ct| self.sema.types.intern_ref(false, ct))
                    .unwrap_or_else(|| self.sema.types.intern_ptr(false, TY_I8));
                Ok(HirExpr {
                    kind: HirExprKind::CStrLit(b.clone()),
                    ty: cstr_ref_ty,
                    span,
                })
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => self.check_path_expr(segs, parent_ty_args, ty_args, expected, span),
            ExprKind::QualifiedPath {
                self_ty: qself,
                trait_path,
                trait_args,
                item,
                ty_args,
            } => self.check_qualified_path_expr(
                qself,
                trait_path.as_deref(),
                trait_args,
                item,
                ty_args,
                expected,
                span,
            ),
            ExprKind::ConstBlock(block) => {
                let cexpr = Expr {
                    kind: ExprKind::ConstBlock(block.clone()),
                    span,
                };
                let prev_touched = self.sema.const_eval_touched_async;
                self.sema.const_eval_touched_async = false;
                let (cv, cty) =
                    self.sema
                        .eval_const_expr(&cexpr, expected, self.mod_id, self.self_ty)?;
                let touched = self.sema.const_eval_touched_async;
                self.sema.const_eval_touched_async = prev_touched || touched;
                if touched && !self.sema.async_layouts_finalized && self.sema.const_eval_depth == 0
                {
                    let sub = self.sema.subst_stack.last().cloned();
                    let gid = self.sema.register_deferred_async_const(
                        None,
                        &cv,
                        cty,
                        cexpr,
                        self.mod_id,
                        self.self_ty,
                        sub,
                        span,
                    );
                    return Ok(HirExpr {
                        kind: HirExprKind::Global(gid),
                        ty: cty,
                        span,
                    });
                }
                Ok(self.const_val_to_hir(&cv, cty, span))
            }
            ExprKind::Block {
                label,
                is_unsafe: _,
                block,
            } => {
                if let Some(lbl) = label {
                    let lid = self.sema.fresh_label_id();
                    let loop_idx = self.loops.len();
                    let eff_expected = expected.or_else(|| {
                        block.tail.as_ref()?;
                        let synth = Expr {
                            kind: ExprKind::Block {
                                label: None,
                                is_unsafe: false,
                                block: block.clone(),
                            },
                            span,
                        };
                        let t = self.quick_infer_expr_ty_ex(&synth, false)?;
                        let is_fn_ptr = matches!(self.sema.types.get(t), TypeKind::FnPtr(_))
                            || self.sema.mono_type_origin.get(&t).is_some_and(|(og, ma)| {
                                Some(*og) == self.sema.core_option_gid()
                                    && matches!(
                                        ma.first(),
                                        Some(MonoArg::Type(it))
                                            if matches!(self.sema.types.get(*it), TypeKind::FnPtr(_))
                                    )
                            });
                        (!self.sema.types.is_unsized(t)
                            && t != TY_NEVER
                            && t != TY_UNIT
                            && !is_fn_ptr)
                            .then_some(t)
                    });
                    self.loops.push(LoopCtx {
                        label: Some(lbl.clone()),
                        label_id: lid,
                        is_block: true,
                        break_ty: eff_expected,
                    });
                    let hb = self.check_labeled_block(block, eff_expected, loop_idx)?;
                    let ctx = self.loops.pop().unwrap();
                    let ty = unify_branch_types(ctx.break_ty.unwrap_or(hb.ty), hb.ty);
                    Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: Some(lid),
                            block: hb,
                        },
                        ty,
                        span,
                    })
                } else {
                    let hb = self.check_block(block, expected)?;
                    let ty = hb.ty;
                    Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: hb,
                        },
                        ty,
                        span,
                    })
                }
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.push_scope();
                let hc = if expr_contains_let(cond) {
                    self.check_if_cond_with_then(cond, then_blk, expected)
                } else {
                    self.check_expr(cond, Some(TY_BOOL))
                };
                let hc = match hc {
                    Ok(c) => c,
                    Err(e) => {
                        self.pop_scope();
                        return Err(e);
                    }
                };
                if hc.ty != TY_BOOL && hc.ty != TY_NEVER {
                    self.pop_scope();
                    return Err(RustError::new(
                        Phase::Sema,
                        cond.span,
                        format!(
                            "`if` condition must be `bool`, found `{}`",
                            self.sema.types.type_name(hc.ty)
                        ),
                    ));
                }
                // Sibling-branch inference when `expected` is `None`:
                // 1) `if c { Err(e) } else { Ok(v) }` (or vice versa) -> `Result<V, E>`
                // 2) `if c { (a0, None) } else { (None, b1) }` across `if/else if/else` -> tuple.
                let caller_expected = expected;
                let mut expected = expected;
                if expected.is_none()
                    && let Some(ee) = else_expr
                    && let Some(inferred_if_ty) = self.infer_if_branches_expected_with_seed_cond(
                        expr_contains_let(cond).then_some(cond.as_ref()),
                        then_blk,
                        ee,
                        &[],
                        span,
                    )
                {
                    expected = Some(inferred_if_ty);
                }
                if expected.is_none()
                    && let Some(ee) = else_expr.as_deref()
                    && let Some(then_tail) = then_blk.tail.as_deref()
                    && let Some((else_stmts, else_tail)) = match &ee.kind {
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().map(|t| (block.stmts.as_slice(), t))
                        }
                        _ => Some((&[][..], ee)),
                    }
                    && let Some((lgid, lv, rv, then_pre_len, else_pre_len, l_arg, r_arg, tup_slot)) = {
                        fn extract_enum2_call<'b>(
                            sema: &crate::rust::sema::Sema,
                            mod_id: usize,
                            e: &'b Expr,
                        ) -> Option<(GenericTypeId, usize, &'b Expr)> {
                            let ExprKind::Call { callee, args } = &e.kind else {
                                return None;
                            };
                            if args.len() != 1 {
                                return None;
                            }
                            let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            else {
                                return None;
                            };
                            if !parent_ty_args.is_empty() || !ty_args.is_empty() {
                                return None;
                            }
                            let (gid, vidx) =
                                sema.resolve_generic_enum_variant_path(segs, mod_id)?;
                            if vidx < 2 && sema.generic_types[gid.0 as usize].generics.len() == 2 {
                                Some((gid, vidx, &args[0]))
                            } else {
                                None
                            }
                        }
                        fn resolve_tail_enum2<'b>(
                            sema: &crate::rust::sema::Sema,
                            mod_id: usize,
                            stmts: &'b [Stmt],
                            e: &'b Expr,
                        ) -> Option<(GenericTypeId, usize, &'b Expr, usize)>
                        {
                            if let Some((g, v, arg)) = extract_enum2_call(sema, mod_id, e) {
                                return Some((g, v, arg, stmts.len()));
                            }
                            if let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &e.kind
                                && segs.len() == 1
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && let Some(Stmt {
                                    kind:
                                        StmtKind::Let {
                                            pat:
                                                Pat {
                                                    kind:
                                                        PatKind::Ident {
                                                            name, subpat: None, ..
                                                        },
                                                    ..
                                                },
                                            ty: None,
                                            init: Some(ie),
                                            else_blk: None,
                                        },
                                    ..
                                }) = stmts.last()
                                && name == &segs[0]
                                && let Some((g, v, arg)) = extract_enum2_call(sema, mod_id, ie)
                            {
                                return Some((g, v, arg, stmts.len() - 1));
                            }
                            None
                        }
                        if let (Some((lgid, lv, la0, t_pre)), Some((rgid, rv, ra0, e_pre))) = (
                            resolve_tail_enum2(self.sema, self.mod_id, &then_blk.stmts, then_tail),
                            resolve_tail_enum2(self.sema, self.mod_id, else_stmts, else_tail),
                        ) && lgid == rgid
                            && lv != rv
                        {
                            Some((lgid, lv, rv, t_pre, e_pre, la0, ra0, None))
                        } else if let (ExprKind::Tuple(t_es), ExprKind::Tuple(e_es)) =
                            (&then_tail.kind, &else_tail.kind)
                            && t_es.len() == e_es.len()
                            && t_es.len() >= 2
                        {
                            (0..t_es.len()).find_map(|slot| {
                                let (lgid, lv, la0, t_pre) = resolve_tail_enum2(
                                    self.sema,
                                    self.mod_id,
                                    &then_blk.stmts,
                                    &t_es[slot],
                                )?;
                                let (rgid, rv, ra0, e_pre) = resolve_tail_enum2(
                                    self.sema,
                                    self.mod_id,
                                    else_stmts,
                                    &e_es[slot],
                                )?;
                                (lgid == rgid && lv != rv).then_some((
                                    lgid,
                                    lv,
                                    rv,
                                    t_pre,
                                    e_pre,
                                    la0,
                                    ra0,
                                    Some((slot, t_es.as_slice(), e_es.as_slice())),
                                ))
                            })
                        } else {
                            None
                        }
                    }
                {
                    type EitherBranchRes =
                        Result<(Vec<HirStmt>, HirExpr, Vec<(usize, HirExpr)>), RustError>;
                    let uninit_before = self.uninit_locals.clone();
                    let then_res = (|| -> EitherBranchRes {
                        let mut hstmts = Vec::new();
                        if then_pre_len > 0 {
                            let tmp_blk = Block {
                                stmts: then_blk.stmts[..then_pre_len].to_vec(),
                                tail: None,
                                span: then_blk.span,
                            };
                            let hb = self.check_block_inner(&tmp_blk, None)?;
                            hstmts = hb.stmts;
                        }
                        let hl = self.check_expr(l_arg, None)?;
                        let mut other_t = Vec::new();
                        if let Some((slot, t_es, _)) = tup_slot {
                            for (j, te) in t_es.iter().enumerate() {
                                if j != slot {
                                    other_t.push((j, self.check_expr(te, None)?));
                                }
                            }
                        }
                        Ok((hstmts, hl, other_t))
                    })();
                    self.pop_scope();
                    let (mut t_hstmts, hl, mut other_t) = then_res?;
                    let uninit_then = core::mem::replace(&mut self.uninit_locals, uninit_before);
                    self.push_scope();
                    let else_res = (|| -> EitherBranchRes {
                        let mut hstmts = Vec::new();
                        if else_pre_len > 0 {
                            let tmp_blk = Block {
                                stmts: else_stmts[..else_pre_len].to_vec(),
                                tail: None,
                                span: ee.span,
                            };
                            let hb = self.check_block_inner(&tmp_blk, None)?;
                            hstmts = hb.stmts;
                        }
                        let hr = self.check_expr(r_arg, None)?;
                        let mut other_e = Vec::new();
                        if let Some((slot, _, e_es)) = tup_slot {
                            for (j, ee_j) in e_es.iter().enumerate() {
                                if j != slot {
                                    let exp_j =
                                        other_t.iter().find(|(k, _)| *k == j).map(|(_, h)| h.ty);
                                    let he_j = self.check_expr(ee_j, exp_j)?;
                                    let he_j = if let Some(ej) = exp_j
                                        && he_j.ty != ej
                                    {
                                        self.coerce_expr(he_j, ej)?
                                    } else {
                                        he_j
                                    };
                                    other_e.push((j, he_j));
                                }
                            }
                        }
                        Ok((hstmts, hr, other_e))
                    })();
                    self.pop_scope();
                    let (e_hstmts, hr, mut other_e) = else_res?;
                    self.uninit_locals.retain(|id| uninit_then.contains(id));
                    let margs = if lv == 0 {
                        vec![MonoArg::Type(hl.ty), MonoArg::Type(hr.ty)]
                    } else {
                        vec![MonoArg::Type(hr.ty), MonoArg::Type(hl.ty)]
                    };
                    let either_ty = self.sema.instantiate_generic_type_mono(lgid, margs, span)?;
                    let (ldisc, rdisc) = match self.sema.types.get(either_ty) {
                        TypeKind::Enum(et) => (
                            et.variants.get(lv).map_or(lv as i128, |v| v.discriminant),
                            et.variants.get(rv).map_or(rv as i128, |v| v.discriminant),
                        ),
                        _ => (lv as i128, rv as i128),
                    };
                    let then_enum = HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: lv,
                            discriminant: ldisc,
                            fields: vec![(0, hl)],
                        },
                        ty: either_ty,
                        span: then_tail.span,
                    };
                    let else_enum = HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: rv,
                            discriminant: rdisc,
                            fields: vec![(0, hr)],
                        },
                        ty: either_ty,
                        span: else_tail.span,
                    };
                    let (res_ty, then_init, else_init) = if let Some((slot, t_es, _)) = tup_slot {
                        let arity = t_es.len();
                        let mut t_elems = Vec::with_capacity(arity);
                        let mut e_elems = Vec::with_capacity(arity);
                        let mut tup_tys = Vec::with_capacity(arity);
                        let mut t_enum_opt = Some(then_enum);
                        let mut e_enum_opt = Some(else_enum);
                        for j in 0..arity {
                            if j == slot {
                                tup_tys.push(either_ty);
                                t_elems.push(t_enum_opt.take().unwrap());
                                e_elems.push(e_enum_opt.take().unwrap());
                            } else {
                                let ti = other_t.iter().position(|(k, _)| *k == j).unwrap();
                                let (_, ht_j) = other_t.remove(ti);
                                let ei = other_e.iter().position(|(k, _)| *k == j).unwrap();
                                let (_, he_j) = other_e.remove(ei);
                                tup_tys.push(ht_j.ty);
                                t_elems.push(ht_j);
                                e_elems.push(he_j);
                            }
                        }
                        let tup_ty = self.sema.types.intern_tuple(tup_tys);
                        (
                            tup_ty,
                            HirExpr {
                                kind: HirExprKind::TupleInit(t_elems),
                                ty: tup_ty,
                                span: then_tail.span,
                            },
                            HirExpr {
                                kind: HirExprKind::TupleInit(e_elems),
                                ty: tup_ty,
                                span: else_tail.span,
                            },
                        )
                    } else {
                        (either_ty, then_enum, else_enum)
                    };
                    let ht = HirBlock {
                        stmts: core::mem::take(&mut t_hstmts),
                        tail: Some(Box::new(then_init)),
                        ty: res_ty,
                        span: then_blk.span,
                    };
                    let he = if e_hstmts.is_empty() {
                        else_init
                    } else {
                        HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts: e_hstmts,
                                    tail: Some(Box::new(else_init)),
                                    ty: res_ty,
                                    span: ee.span,
                                },
                            },
                            ty: res_ty,
                            span: ee.span,
                        }
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(hc),
                            then_blk: ht,
                            else_expr: Some(Box::new(he)),
                        },
                        ty: res_ty,
                        span,
                    });
                }
                let then_has_bare_none = then_blk
                    .tail
                    .as_deref()
                    .is_some_and(expr_contains_bare_none);
                let then_is_bare_result = then_blk.tail.as_deref().is_some_and(|t| {
                    matches!(
                        &t.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                                )
                    )
                });
                let mut expr_all_branches_need_hint_rec = |e: &Expr| -> bool {
                    fn go(e: &Expr) -> bool {
                        match &e.kind {
                            ExprKind::Block { block, .. } => {
                                let Some(t) = block.tail.as_deref() else {
                                    return false;
                                };
                                if go(t) {
                                    return true;
                                }
                                if let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &t.kind
                                    && segs.len() == 1
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                {
                                    for st in block.stmts.iter().rev() {
                                        if let StmtKind::Let {
                                            pat:
                                                Pat {
                                                    kind:
                                                        PatKind::Ident {
                                                            name, subpat: None, ..
                                                        },
                                                    ..
                                                },
                                            ty: None,
                                            init: Some(ie),
                                            ..
                                        } = &st.kind
                                            && name == &segs[0]
                                        {
                                            return go(ie);
                                        }
                                    }
                                }
                                false
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                then_blk.tail.as_deref().is_some_and(go)
                                    && else_expr.as_deref().is_none_or(go)
                            }
                            _ => expr_needs_inference_hint(e),
                        }
                    }
                    go(e)
                };
                let then_all_need_hint = then_blk
                    .tail
                    .as_deref()
                    .is_some_and(&mut expr_all_branches_need_hint_rec);
                let else_all_need_hint = else_expr
                    .as_deref()
                    .is_some_and(&mut expr_all_branches_need_hint_rec);
                let then_has_empty_ctor_tuple = then_blk.tail.as_deref().is_some_and(|t| {
                    matches!(&t.kind, ExprKind::Tuple(es) if es.iter().any(|e| {
                        let inner = match &e.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                            _ => e,
                        };
                        matches!(
                            &inner.kind,
                            ExprKind::Call { callee, args }
                                if args.is_empty()
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.last().map(String::as_str) == Some("new")
                                    )
                        )
                    }))
                });
                let then_has_untyped_local_tuple = then_blk.tail.as_deref().is_some_and(|t| {
                    let ExprKind::Tuple(es) = &t.kind else {
                        return false;
                    };
                    let expr_has_untyped_float = |le: &Expr| -> bool {
                        is_untyped_float_expr(le)
                            || matches!(
                                &le.kind,
                                ExprKind::StructLit { fields, .. }
                                    if !fields.is_empty()
                                        && fields.iter().any(|(_, fe)| is_untyped_float_expr(fe))
                            )
                    };
                    es.iter().any(|e| {
                        expr_has_untyped_float(e)
                            || (matches!(&e.kind, ExprKind::Path { segs, parent_ty_args, ty_args } if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty())
                                && {
                                    let ExprKind::Path { segs, .. } = &e.kind else {
                                        unreachable!()
                                    };
                                    then_blk.stmts.iter().rev().any(|st| {
                                        matches!(
                                            &st.kind,
                                            StmtKind::Let {
                                                pat: Pat { kind: PatKind::Ident { name, subpat: None, .. }, .. },
                                                ty: None,
                                                init: Some(le),
                                                ..
                                            } if name == &segs[0] && expr_has_untyped_float(le)
                                        )
                                    })
                                })
                    })
                });
                let check_else_first = expected.is_none()
                    && else_expr.is_some()
                    && ((then_has_empty_ctor_tuple || then_has_untyped_local_tuple)
                        && !is_untyped_int_expr(else_expr.as_deref().unwrap())
                        && !is_untyped_float_expr(else_expr.as_deref().unwrap())
                        && !is_bare_none_path(else_expr.as_deref().unwrap())
                        || then_all_need_hint
                            && !else_all_need_hint
                            && !is_untyped_int_expr(else_expr.as_deref().unwrap())
                            && !is_untyped_float_expr(else_expr.as_deref().unwrap())
                        || (!expr_contains_let(cond)
                            && (then_is_bare_result
                                || then_blk.tail.as_deref().is_some_and(|t| {
                                    expr_needs_inference_hint(t)
                                        || self.expr_has_unbound_generic_ret(t)
                                }))
                            && !(is_untyped_int_expr(else_expr.as_deref().unwrap())
                                || is_untyped_float_expr(else_expr.as_deref().unwrap())
                                || (!then_has_bare_none
                                    && super::ast_util::expr_has_untyped_num_lit({
                                        let ee = else_expr.as_deref().unwrap();
                                        match &ee.kind {
                                            ExprKind::Block { block, .. } => {
                                                block.tail.as_deref().unwrap_or(ee)
                                            }
                                            _ => ee,
                                        }
                                    }))
                                || is_bare_none_path(else_expr.as_deref().unwrap())
                                || expr_first_branch_has_bare_none(
                                    else_expr.as_deref().unwrap(),
                                )
                                || (expr_needs_inference_hint(else_expr.as_deref().unwrap())
                                    && !matches!(
                                        &else_expr.as_deref().unwrap().kind,
                                        ExprKind::Path { .. }
                                    )
                                    && !then_has_bare_none
                                    && !then_is_bare_result
                                    && self
                                        .quick_infer_expr_ty(else_expr.as_deref().unwrap())
                                        .is_none())
                                || (!then_is_bare_result
                                    && !then_has_bare_none
                                    && self.expr_has_unbound_generic_ret(
                                        else_expr.as_deref().unwrap(),
                                    )))));
                if check_else_first && let Some(ee) = else_expr {
                    let uninit_before = self.uninit_locals.clone();
                    let saved_cond_locals = core::mem::take(self.scopes.last_mut().unwrap());
                    self.pop_scope();
                    let he = self.check_expr(ee, None)?;
                    let uninit_else = core::mem::replace(&mut self.uninit_locals, uninit_before);
                    self.push_scope();
                    *self.scopes.last_mut().unwrap() = saved_cond_locals;
                    let ht_res = self.check_block(then_blk, (he.ty != TY_NEVER).then_some(he.ty));
                    self.pop_scope();
                    let ht = ht_res?;
                    if ht.ty == TY_NEVER && he.ty != TY_NEVER {
                        self.uninit_locals = uninit_else;
                    } else if ht.ty != TY_NEVER && he.ty != TY_NEVER {
                        self.uninit_locals.retain(|id| uninit_else.contains(id));
                    }
                    let mut ty = unify_branch_types(ht.ty, he.ty);
                    if ht.ty != he.ty && ht.ty != TY_NEVER && he.ty != TY_NEVER {
                        match (
                            self.sema.types.get(ht.ty).clone(),
                            self.sema.types.get(he.ty).clone(),
                        ) {
                            (
                                TypeKind::Ptr {
                                    mutable: m1,
                                    inner: i1,
                                },
                                TypeKind::Ptr {
                                    mutable: m2,
                                    inner: i2,
                                },
                            ) if i1 == i2 && m1 != m2 => {
                                ty = self.sema.types.intern_ptr(false, i1);
                            }
                            (
                                TypeKind::Ref {
                                    mutable: m1,
                                    inner: i1,
                                },
                                TypeKind::Ref {
                                    mutable: m2,
                                    inner: i2,
                                },
                            ) if i1 == i2 && m1 != m2 => {
                                ty = self.sema.types.intern_ref(false, i1);
                            }
                            (
                                TypeKind::Ref {
                                    mutable: m1,
                                    inner: i1,
                                },
                                TypeKind::Ref {
                                    mutable: m2,
                                    inner: i2,
                                },
                            ) => match (
                                self.sema.types.get(i1).clone(),
                                self.sema.types.get(i2).clone(),
                            ) {
                                (TypeKind::Array { elem: e1, .. }, TypeKind::Slice(e2))
                                | (TypeKind::Slice(e1), TypeKind::Array { elem: e2, .. })
                                    if e1 == e2 =>
                                {
                                    let sl = self.sema.types.intern_slice(e1);
                                    ty = self.sema.types.intern_ref(m1 && m2, sl);
                                }
                                (
                                    TypeKind::Array { elem: e1, len: l1 },
                                    TypeKind::Array { elem: e2, len: l2 },
                                ) if e1 == e2 && l1 != l2 => {
                                    let sl = self.sema.types.intern_slice(e1);
                                    ty = self.sema.types.intern_ref(m1 && m2, sl);
                                }
                                _ => {
                                    if let Some(unified) = self.unify_ref_deref_branch(ht.ty, he.ty)
                                    {
                                        ty = unified;
                                    }
                                }
                            },
                            _ => {
                                if let (Some(c1), Some(c2)) = (
                                    self.sema.closures.get(&ht.ty),
                                    self.sema.closures.get(&he.ty),
                                ) && c1.plain_fn.is_some()
                                    && c2.plain_fn.is_some()
                                    && c1.params == c2.params
                                    && c1.ret == c2.ret
                                {
                                    let fp = FnPtrType {
                                        params: c1.params.clone(),
                                        ret: c1.ret,
                                        is_c_abi: false,
                                        is_variadic: false,
                                    };
                                    ty = self.sema.types.intern_fn_ptr(fp);
                                }
                            }
                        }
                    }
                    let ht = self.coerce_block(ht, ty)?;
                    let he = self.coerce_expr(he, ty)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(hc),
                            then_blk: ht,
                            else_expr: Some(Box::new(he)),
                        },
                        ty,
                        span,
                    });
                }
                if expected.is_none()
                    && let Some(ee) = else_expr
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    let is_vec_new = |e: &Expr| -> bool {
                        let inner = match &e.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                            _ => e,
                        };
                        matches!(
                            &inner.kind,
                            ExprKind::Call { callee, args }
                                if args.is_empty()
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.len() >= 2
                                                && segs[segs.len() - 2] == "Vec"
                                                && segs.last().map(String::as_str) == Some("new")
                                    )
                        )
                    };
                    let collect_iter_elem = |this: &mut Self, e: &Expr| -> Option<TypeId> {
                        let inner = match &e.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                            _ => e,
                        };
                        if let ExprKind::MethodCall {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } = &inner.kind
                            && method == "collect"
                            && ty_args.is_empty()
                            && args.is_empty()
                        {
                            this.infer_for_iter_elem_ty(receiver, false)
                        } else {
                            None
                        }
                    };
                    let inferred_vec_elem = if is_vec_new(ee) {
                        then_blk
                            .tail
                            .as_deref()
                            .and_then(|t| collect_iter_elem(self, t))
                    } else if then_blk.tail.as_deref().is_some_and(is_vec_new) {
                        collect_iter_elem(self, ee)
                    } else {
                        None
                    };
                    if let Some(et) = inferred_vec_elem
                        && !self.sema.types.is_unsized(et)
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(et)],
                            span,
                        )
                    {
                        expected = Some(vt);
                    }
                }
                if expected.is_none()
                    && then_blk.tail.as_deref().is_some_and(|t| {
                        expr_needs_inference_hint(t)
                            || expr_is_closure_like(t)
                            || matches!(&t.kind, ExprKind::Async { .. })
                            || matches!(
                                &t.kind,
                                ExprKind::Call { args, .. }
                                    if args.len() == 1
                                        && matches!(&args[0].kind, ExprKind::Async { .. })
                            )
                    })
                    && let Some(ee_ty) = else_expr
                        .as_deref()
                        .filter(|ee| !super::ast_util::expr_has_untyped_num_lit(ee))
                        .and_then(|ee| self.quick_infer_expr_ty(ee))
                {
                    expected = Some(ee_ty);
                }
                let uninit_before = self.uninit_locals.clone();
                let is_vec_new_else = else_expr.as_deref().is_some_and(|ee| {
                    let inner = match &ee.kind {
                        ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(ee),
                        _ => ee,
                    };
                    matches!(
                        &inner.kind,
                        ExprKind::Call { callee, args }
                            if args.is_empty()
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && segs.len() >= 2
                                            && segs[segs.len() - 2] == "Vec"
                                            && segs.last().map(String::as_str) == Some("new")
                                )
                    )
                });
                let ht_res = if expected.is_none()
                    && is_vec_new_else
                    && then_blk.stmts.is_empty()
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Some(tail) = then_blk.tail.as_deref()
                    && let Some((recv, tail_span)) = (|| {
                        let inner = match &tail.kind {
                            ExprKind::Block { block, .. } if block.stmts.is_empty() => {
                                block.tail.as_deref()?
                            }
                            _ => tail,
                        };
                        if let ExprKind::MethodCall {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } = &inner.kind
                            && method == "collect"
                            && ty_args.is_empty()
                            && args.is_empty()
                        {
                            Some((receiver.as_ref(), inner.span))
                        } else {
                            None
                        }
                    })() {
                    (|| -> Result<HirBlock, RustError> {
                        let hrecv = self.check_expr(recv, None)?;
                        let col_exp = self
                            .sema
                            .core_trait_id("iter", "Iterator")
                            .and_then(|tid| {
                                self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item")
                            })
                            .filter(|&it| !self.sema.types.is_unsized(it))
                            .and_then(|it| {
                                self.sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(it)],
                                        span,
                                    )
                                    .ok()
                            });
                        let hcol = self.check_method_call_on_hir(
                            hrecv,
                            recv.span,
                            "collect",
                            &[],
                            &[],
                            col_exp,
                            tail_span,
                            0,
                        )?;
                        let ty = hcol.ty;
                        Ok(HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(hcol)),
                            ty,
                            span: then_blk.span,
                        })
                    })()
                } else {
                    self.check_block(then_blk, expected)
                };
                self.pop_scope();
                let ht = ht_res?;
                if let Some(ee) = else_expr {
                    let uninit_then = core::mem::replace(&mut self.uninit_locals, uninit_before);
                    let prefer_expected = caller_expected.is_some_and(|exp| {
                        self.is_coercive_branch_expected(exp)
                            || matches!(
                                (self.sema.types.get(exp), self.sema.types.get(ht.ty)),
                                (
                                    TypeKind::Ptr {
                                        mutable: false,
                                        inner: ei,
                                    },
                                    TypeKind::Ptr {
                                        mutable: true,
                                        inner: hi,
                                    },
                                ) if ei == hi
                            )
                            || matches!(
                                (self.sema.types.get(exp), self.sema.types.get(ht.ty)),
                                (TypeKind::Ref { mutable: false, .. }, TypeKind::Ref { .. })
                                    | (
                                        TypeKind::Ref { mutable: true, .. },
                                        TypeKind::Ref { mutable: true, .. }
                                    )
                            )
                    });
                    let exp_else = if prefer_expected {
                        caller_expected
                    } else if ht.ty != TY_NEVER {
                        Some(ht.ty)
                    } else {
                        expected
                    };
                    let he = match self.check_expr(ee, exp_else) {
                        Ok(v) => v,
                        Err(err)
                            if caller_expected.is_none()
                                && exp_else == Some(ht.ty)
                                && err.message.starts_with("mismatched types")
                                && matches!(self.sema.types.get(ht.ty), TypeKind::Ref { .. }) =>
                        {
                            match self.check_expr(ee, None) {
                                Ok(v) => v,
                                Err(_) => return Err(err),
                            }
                        }
                        Err(err) => return Err(err),
                    };
                    if ht.ty != TY_NEVER && he.ty == TY_NEVER {
                        self.uninit_locals = uninit_then;
                    } else if ht.ty != TY_NEVER && he.ty != TY_NEVER {
                        self.uninit_locals.retain(|id| uninit_then.contains(id));
                    }
                    let mut ty = if prefer_expected
                        && ht.ty != he.ty
                        && ht.ty != TY_NEVER
                        && he.ty != TY_NEVER
                    {
                        caller_expected.unwrap()
                    } else {
                        unify_branch_types(ht.ty, he.ty)
                    };
                    if caller_expected.is_none()
                        && ht.ty != he.ty
                        && ht.ty != TY_NEVER
                        && he.ty != TY_NEVER
                    {
                        match (
                            self.sema.types.get(ht.ty).clone(),
                            self.sema.types.get(he.ty).clone(),
                        ) {
                            (
                                TypeKind::Ptr {
                                    mutable: m1,
                                    inner: i1,
                                },
                                TypeKind::Ptr {
                                    mutable: m2,
                                    inner: i2,
                                },
                            ) if i1 == i2 && m1 != m2 => {
                                ty = self.sema.types.intern_ptr(false, i1);
                            }
                            (
                                TypeKind::Ref {
                                    mutable: m1,
                                    inner: i1,
                                },
                                TypeKind::Ref {
                                    mutable: m2,
                                    inner: i2,
                                },
                            ) if i1 == i2 && m1 != m2 => {
                                ty = self.sema.types.intern_ref(false, i1);
                            }
                            (
                                TypeKind::Ref {
                                    mutable: m1,
                                    inner: i1,
                                },
                                TypeKind::Ref {
                                    mutable: m2,
                                    inner: i2,
                                },
                            ) => match (
                                self.sema.types.get(i1).clone(),
                                self.sema.types.get(i2).clone(),
                            ) {
                                (TypeKind::Array { elem: e1, .. }, TypeKind::Slice(e2))
                                | (TypeKind::Slice(e1), TypeKind::Array { elem: e2, .. })
                                    if e1 == e2 =>
                                {
                                    let sl = self.sema.types.intern_slice(e1);
                                    ty = self.sema.types.intern_ref(m1 && m2, sl);
                                }
                                (
                                    TypeKind::Array { elem: e1, len: l1 },
                                    TypeKind::Array { elem: e2, len: l2 },
                                ) if e1 == e2 && l1 != l2 => {
                                    let sl = self.sema.types.intern_slice(e1);
                                    ty = self.sema.types.intern_ref(m1 && m2, sl);
                                }
                                _ => {
                                    if let Some(unified) = self.unify_ref_deref_branch(ht.ty, he.ty)
                                    {
                                        ty = unified;
                                    }
                                }
                            },
                            _ => {
                                if let (Some(c1), Some(c2)) = (
                                    self.sema.closures.get(&ht.ty),
                                    self.sema.closures.get(&he.ty),
                                ) && c1.plain_fn.is_some()
                                    && c2.plain_fn.is_some()
                                    && c1.params == c2.params
                                    && c1.ret == c2.ret
                                {
                                    let fp = FnPtrType {
                                        params: c1.params.clone(),
                                        ret: c1.ret,
                                        is_c_abi: false,
                                        is_variadic: false,
                                    };
                                    ty = self.sema.types.intern_fn_ptr(fp);
                                }
                            }
                        }
                    }
                    let ht = self.coerce_block(ht, ty)?;
                    let he = self.coerce_expr(he, ty)?;
                    Ok(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(hc),
                            then_blk: ht,
                            else_expr: Some(Box::new(he)),
                        },
                        ty,
                        span,
                    })
                } else {
                    if ht.ty == TY_NEVER {
                        self.uninit_locals = uninit_before;
                    } else {
                        self.uninit_locals.retain(|id| uninit_before.contains(id));
                    }
                    Ok(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(hc),
                            then_blk: ht,
                            else_expr: None,
                        },
                        ty: TY_UNIT,
                        span,
                    })
                }
            }
            ExprKind::Let { pat, scrutinee } => self.check_let_expr(pat, scrutinee, None, span),
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, then_blk, expected);
                let hs = self.check_expr(scrutinee, scrut_exp)?;
                let mut hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
                if matches!(pat.kind, PatKind::Slice { .. })
                    && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(hs.ty)
                    && !matches!(
                        self.sema.types.get(inner),
                        TypeKind::Slice(_) | TypeKind::Array { .. }
                    )
                {
                    let slice_elem = self.sema.vec_elem_ty(inner).or_else(|| {
                        let dtid = self.sema.core_trait_id("ops", "Deref")?;
                        let tgt = self.sema.resolve_assoc_type(inner, Some(dtid), "Target")?;
                        match self.sema.types.get(tgt) {
                            TypeKind::Slice(e) => Some(*e),
                            _ => None,
                        }
                    });
                    if let Some(elem) = slice_elem {
                        let sl = self.sema.types.intern_slice(elem);
                        let sl_ref = self.sema.types.intern_ref(mutable, sl);
                        if let Ok(coerced) = self.coerce_expr(hs.clone(), sl_ref) {
                            hs = coerced;
                        }
                    }
                }
                let sty = hs.ty;
                let caller_expected = expected;
                let mut expected = expected;
                let pre_else_ty = if expected.is_none() {
                    else_expr
                        .as_deref()
                        .and_then(|ee| self.quick_infer_expr_ty(ee))
                } else {
                    None
                };
                let else_shadowed = else_expr.as_deref().is_some_and(|ee| {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    pnames
                        .iter()
                        .any(|n| super::ast_util::expr_mentions_ident(ee, n))
                });
                self.push_scope();
                let hpat = self.check_pat(pat, sty)?;
                if expected.is_none()
                    && !else_shadowed
                    && let Some(ee) = else_expr
                    && let Some(inferred_if_ty) =
                        self.infer_if_branches_expected(then_blk, ee, span)
                {
                    expected = Some(inferred_if_ty);
                }
                if expected.is_none()
                    && let Some(ee) = else_expr
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    let is_vec_new = |e: &Expr| -> bool {
                        let inner = match &e.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                            _ => e,
                        };
                        matches!(
                            &inner.kind,
                            ExprKind::Call { callee, args }
                                if args.is_empty()
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.len() >= 2
                                                && segs[segs.len() - 2] == "Vec"
                                                && segs.last().map(String::as_str) == Some("new")
                                    )
                        )
                    };
                    let collect_iter_elem = |this: &mut Self, e: &Expr| -> Option<TypeId> {
                        let inner = match &e.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(e),
                            _ => e,
                        };
                        if let ExprKind::MethodCall {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } = &inner.kind
                            && method == "collect"
                            && ty_args.is_empty()
                            && args.is_empty()
                        {
                            this.infer_for_iter_elem_ty(receiver, false)
                        } else {
                            None
                        }
                    };
                    let inferred_vec_elem = if is_vec_new(ee) {
                        then_blk
                            .tail
                            .as_deref()
                            .and_then(|t| collect_iter_elem(self, t))
                    } else if then_blk.tail.as_deref().is_some_and(is_vec_new) {
                        collect_iter_elem(self, ee)
                    } else {
                        None
                    };
                    if let Some(et) = inferred_vec_elem
                        && !self.sema.types.is_unsized(et)
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(et)],
                            span,
                        )
                    {
                        expected = Some(vt);
                    }
                }
                if expected.is_none()
                    && then_blk.tail.as_deref().is_some_and(|t| {
                        expr_needs_inference_hint(t)
                            || expr_is_closure_like(t)
                            || matches!(&t.kind, ExprKind::Async { .. })
                            || matches!(
                                &t.kind,
                                ExprKind::Call { args, .. }
                                    if args.len() == 1
                                        && matches!(&args[0].kind, ExprKind::Async { .. })
                            )
                    })
                    && let Some(ee_ty) = pre_else_ty
                {
                    expected = Some(ee_ty);
                }
                let uninit_before = self.uninit_locals.clone();
                let mut iflet_all_need_hint = |e: &Expr| -> bool {
                    fn go(e: &Expr) -> bool {
                        match &e.kind {
                            ExprKind::Block { block, .. } => {
                                let Some(t) = block.tail.as_deref() else {
                                    return false;
                                };
                                if go(t) {
                                    return true;
                                }
                                if let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &t.kind
                                    && segs.len() == 1
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                {
                                    for st in block.stmts.iter().rev() {
                                        if let StmtKind::Let {
                                            pat:
                                                Pat {
                                                    kind:
                                                        PatKind::Ident {
                                                            name, subpat: None, ..
                                                        },
                                                    ..
                                                },
                                            ty: None,
                                            init: Some(ie),
                                            ..
                                        } = &st.kind
                                            && name == &segs[0]
                                        {
                                            return go(ie);
                                        }
                                    }
                                }
                                false
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                then_blk.tail.as_deref().is_some_and(go)
                                    && else_expr.as_deref().is_none_or(go)
                            }
                            _ => expr_needs_inference_hint(e),
                        }
                    }
                    go(e)
                };
                let (ht, else_body, ty) = if expected.is_none()
                    && let Some(ee) = else_expr
                    && then_blk
                        .tail
                        .as_deref()
                        .is_some_and(&mut iflet_all_need_hint)
                    && !iflet_all_need_hint(ee)
                    && !is_untyped_int_expr(ee)
                    && !is_untyped_float_expr(ee)
                {
                    let saved_pat_locals = core::mem::take(self.scopes.last_mut().unwrap());
                    self.pop_scope();
                    let he = self.check_expr(ee, None)?;
                    let uninit_else = core::mem::replace(&mut self.uninit_locals, uninit_before);
                    self.push_scope();
                    *self.scopes.last_mut().unwrap() = saved_pat_locals;
                    let ht_res =
                        self.check_block_inner(then_blk, (he.ty != TY_NEVER).then_some(he.ty));
                    self.pop_scope();
                    let ht = ht_res?;
                    if ht.ty == TY_NEVER && he.ty != TY_NEVER {
                        self.uninit_locals = uninit_else;
                    } else if ht.ty != TY_NEVER && he.ty != TY_NEVER {
                        self.uninit_locals.retain(|id| uninit_else.contains(id));
                    }
                    let ty = unify_branch_types(ht.ty, he.ty);
                    let he = self.coerce_expr(he, ty)?;
                    (ht, he, ty)
                } else {
                    let is_vec_new_else = else_expr.as_deref().is_some_and(|ee| {
                        let inner = match &ee.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(ee),
                            _ => ee,
                        };
                        matches!(
                            &inner.kind,
                            ExprKind::Call { callee, args }
                                if args.is_empty()
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.len() >= 2
                                                && segs[segs.len() - 2] == "Vec"
                                                && segs.last().map(String::as_str) == Some("new")
                                    )
                        )
                    });
                    let ht = if expected.is_none()
                        && is_vec_new_else
                        && then_blk.stmts.is_empty()
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Some(tail) = then_blk.tail.as_deref()
                        && let Some((recv, tail_span)) = (|| {
                            let inner = match &tail.kind {
                                ExprKind::Block { block, .. } if block.stmts.is_empty() => {
                                    block.tail.as_deref()?
                                }
                                _ => tail,
                            };
                            if let ExprKind::MethodCall {
                                receiver,
                                method,
                                ty_args,
                                args,
                            } = &inner.kind
                                && method == "collect"
                                && ty_args.is_empty()
                                && args.is_empty()
                            {
                                Some((receiver.as_ref(), inner.span))
                            } else {
                                None
                            }
                        })() {
                        let hrecv = self.check_expr(recv, None)?;
                        let col_exp = self
                            .sema
                            .core_trait_id("iter", "Iterator")
                            .and_then(|tid| {
                                self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item")
                            })
                            .filter(|&it| !self.sema.types.is_unsized(it))
                            .and_then(|it| {
                                self.sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(it)],
                                        span,
                                    )
                                    .ok()
                            });
                        let hcol = self.check_method_call_on_hir(
                            hrecv,
                            recv.span,
                            "collect",
                            &[],
                            &[],
                            col_exp,
                            tail_span,
                            0,
                        )?;
                        let ty = hcol.ty;
                        HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(hcol)),
                            ty,
                            span: then_blk.span,
                        }
                    } else {
                        let else_partial_te = if expected.is_none()
                            && self.expected_partial_ty.is_none()
                            && let Some(ee) = else_expr.as_deref()
                        {
                            let mut inner = ee;
                            while let ExprKind::Block { block: b, .. } = &inner.kind {
                                if b.stmts.is_empty()
                                    && let Some(t) = b.tail.as_deref()
                                {
                                    inner = t;
                                } else {
                                    break;
                                }
                            }
                            if let ExprKind::Call { callee, args } = &inner.kind
                                && args.is_empty()
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && segs.len() >= 2
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && matches!(
                                    segs.last().map(String::as_str),
                                    Some("default" | "new")
                                )
                                && let Some(cgid) = self
                                    .sema
                                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                            {
                                let arity = self.sema.generic_types[cgid.0 as usize].generics.len();
                                Some(TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: segs[..segs.len() - 1].to_vec(),
                                        args: (0..arity)
                                            .map(|_| {
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Infer,
                                                    span: inner.span,
                                                })
                                            })
                                            .collect(),
                                    },
                                    span: inner.span,
                                })
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if let Some(pte) = else_partial_te {
                            let prev_ep =
                                self.expected_partial_ty.replace((self.mod_id, pte, None));
                            let r = self.check_block_inner(then_blk, None);
                            self.expected_partial_ty = prev_ep;
                            r?
                        } else {
                            self.check_block_inner(then_blk, expected)?
                        }
                    };
                    self.pop_scope();
                    let (else_body, ty) = if let Some(ee) = else_expr {
                        let uninit_then =
                            core::mem::replace(&mut self.uninit_locals, uninit_before);
                        let prefer_expected = caller_expected.is_some_and(|exp| {
                            self.is_coercive_branch_expected(exp)
                                || matches!(
                                    (self.sema.types.get(exp), self.sema.types.get(ht.ty)),
                                    (
                                        TypeKind::Ptr {
                                            mutable: false,
                                            inner: ei,
                                        },
                                        TypeKind::Ptr {
                                            mutable: true,
                                            inner: hi,
                                        },
                                    ) if ei == hi
                                )
                                || matches!(
                                    (self.sema.types.get(exp), self.sema.types.get(ht.ty)),
                                    (TypeKind::Ref { mutable: false, .. }, TypeKind::Ref { .. })
                                        | (
                                            TypeKind::Ref { mutable: true, .. },
                                            TypeKind::Ref { mutable: true, .. }
                                        )
                                )
                        });
                        let exp_else = if prefer_expected {
                            caller_expected
                        } else if ht.ty != TY_NEVER {
                            Some(ht.ty)
                        } else {
                            expected
                        };
                        let he = match self.check_expr(ee, exp_else) {
                            Ok(v) => v,
                            Err(err)
                                if caller_expected.is_none()
                                    && exp_else == Some(ht.ty)
                                    && err.message.starts_with("mismatched types")
                                    && matches!(
                                        self.sema.types.get(ht.ty),
                                        TypeKind::Ref { .. }
                                    ) =>
                            {
                                match self.check_expr(ee, None) {
                                    Ok(v) => v,
                                    Err(_) => return Err(err),
                                }
                            }
                            Err(err) => return Err(err),
                        };
                        if ht.ty != TY_NEVER && he.ty == TY_NEVER {
                            self.uninit_locals = uninit_then;
                        } else if ht.ty != TY_NEVER && he.ty != TY_NEVER {
                            self.uninit_locals.retain(|id| uninit_then.contains(id));
                        }
                        let mut ty = if prefer_expected
                            && ht.ty != he.ty
                            && ht.ty != TY_NEVER
                            && he.ty != TY_NEVER
                        {
                            caller_expected.unwrap()
                        } else {
                            unify_branch_types(ht.ty, he.ty)
                        };
                        if caller_expected.is_none()
                            && ht.ty != he.ty
                            && ht.ty != TY_NEVER
                            && he.ty != TY_NEVER
                            && let Some(unified) = self.unify_ref_deref_branch(ht.ty, he.ty)
                        {
                            ty = unified;
                        }
                        (self.coerce_expr(he, ty)?, ty)
                    } else {
                        if ht.ty == TY_NEVER {
                            self.uninit_locals = uninit_before;
                        } else {
                            self.uninit_locals.retain(|id| uninit_before.contains(id));
                        }
                        (
                            HirExpr {
                                kind: HirExprKind::Unit,
                                ty: TY_UNIT,
                                span,
                            },
                            TY_UNIT,
                        )
                    };
                    (ht, else_body, ty)
                };
                let ht_coerced = if else_expr.is_some() {
                    self.coerce_block(ht, ty)?
                } else {
                    ht
                };
                let then_expr = HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: ht_coerced,
                    },
                    ty: if else_expr.is_some() { ty } else { TY_UNIT },
                    span: then_blk.span,
                };
                Ok(HirExpr {
                    kind: HirExprKind::Match {
                        scrutinee: Box::new(hs),
                        arms: vec![
                            HirMatchArm {
                                pat: hpat,
                                guard: None,
                                body: then_expr,
                                span: then_blk.span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::Wildcard,
                                    ty: sty,
                                    span,
                                },
                                guard: None,
                                body: else_body,
                                span,
                            },
                        ],
                        drop_before_else: true,
                    },
                    ty,
                    span,
                })
            }
            ExprKind::Match { scrutinee, arms } => {
                // Propagate `expected` into `match e { Ok(v) => v / Some(v), ... }`
                // only when the scrutinee actually needs an inference hint.
                let mut scrut_exp: Option<TypeId> = None;
                let scrut_needs_hint = (expr_needs_inference_hint(scrutinee)
                    || self.expr_has_unbound_generic_ret(scrutinee))
                    && self.quick_infer_expr_ty(scrutinee).is_none();
                if scrut_needs_hint
                    && let Some(ok_ty) = arms.iter().find_map(|a| {
                        fn expr_returns_ok_var(e: &Expr, var: &str) -> bool {
                            match &e.kind {
                                ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } if method == "into" && args.is_empty() => {
                                    expr_returns_ok_var(receiver, var)
                                }
                                ExprKind::Call { callee, args } if args.len() == 1 => {
                                    matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.last().map(String::as_str) == Some("Ok")
                                    ) && super::ast_util::is_var_path(&args[0], var)
                                }
                                ExprKind::Block { block, .. } => block
                                    .tail
                                    .as_deref()
                                    .is_some_and(|t| expr_returns_ok_var(t, var)),
                                ExprKind::If {
                                    then_blk,
                                    else_expr,
                                    ..
                                } => {
                                    then_blk
                                        .tail
                                        .as_deref()
                                        .is_some_and(|t| expr_returns_ok_var(t, var))
                                        || else_expr
                                            .as_deref()
                                            .is_some_and(|el| expr_returns_ok_var(el, var))
                                }
                                _ => false,
                            }
                        }
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Ok")
                            && elems.len() == 1
                        {
                            if let PatKind::Ident { name, .. } = &elems[0].kind {
                                let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind
                                {
                                    self.unwrap_var_use(rv, name, self.ret_ty)
                                } else if let Some(exp_ty) = expected {
                                    self.unwrap_var_use(&a.body, name, exp_ty)
                                } else {
                                    None
                                };
                                res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                            } else if let PatKind::Tuple {
                                elems: tup_elems, ..
                            } = &elems[0].kind
                                && (tup_elems.len() == 1 || tup_elems.len() == 2)
                                && let PatKind::Ident { name, .. } = &tup_elems[0].kind
                                && let Some(ok_exp) = expected
                                    .and_then(|mut et| {
                                        if let Some((pgid, pmargs)) =
                                            self.sema.mono_type_origin.get(&et)
                                            && Some(*pgid) == self.sema.core_poll_gid()
                                            && let Some(MonoArg::Type(inner_t)) = pmargs.first()
                                        {
                                            et = *inner_t;
                                        }
                                        let (gid, margs) = self.sema.mono_type_origin.get(&et)?;
                                        if Some(*gid) == self.sema.core_result_gid()
                                            && let Some(MonoArg::Type(t)) = margs.first()
                                        {
                                            Some(*t)
                                        } else {
                                            None
                                        }
                                    })
                                    .or(self.provisional_result_ok)
                                && expr_returns_ok_var(&a.body, name)
                            {
                                if tup_elems.len() == 1 {
                                    Some(self.sema.types.intern_tuple(vec![ok_exp]))
                                } else {
                                    Some(self.sema.types.intern_tuple(vec![ok_exp, TY_UNIT]))
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let err_hint = arms
                        .iter()
                        .find_map(|a| {
                            if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                                && path.last().map(String::as_str) == Some("Err")
                                && elems.len() == 1
                                && let PatKind::Ident { name, .. } = &elems[0].kind
                            {
                                let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind
                                {
                                    self.unwrap_var_use(rv, name, self.ret_ty)
                                } else if let Some(exp_ty) = expected {
                                    self.unwrap_var_use(&a.body, name, exp_ty)
                                } else {
                                    None
                                };
                                res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                                && let Some(ev) = ret_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                            {
                                Some(ev.fields[0].ty)
                            } else {
                                None
                            }
                        })
                        .unwrap_or(TY_UNIT);
                    if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_hint)],
                        span,
                    ) {
                        scrut_exp = Some(rt);
                    }
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(ready_ty) = arms.iter().find_map(|a| {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Ready")
                            && elems.len() == 1
                            && let PatKind::Ident { name, .. } = &elems[0].kind
                        {
                            let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                                self.unwrap_var_use(rv, name, self.ret_ty)
                            } else if let Some(exp_ty) = expected {
                                self.unwrap_var_use(&a.body, name, exp_ty)
                            } else {
                                None
                            };
                            res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                        } else {
                            None
                        }
                    })
                    && let Some(poll_gid) = self.sema.resolve_generic_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("task"),
                            String::from("Poll"),
                        ],
                        self.mod_id,
                    )
                    && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                        poll_gid,
                        vec![MonoArg::Type(ready_ty)],
                        span,
                    )
                {
                    scrut_exp = Some(pt);
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(some_ty) = arms.iter().find_map(|a| {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let PatKind::Ident { name, .. } = &elems[0].kind
                        {
                            let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                                self.unwrap_var_use(rv, name, self.ret_ty)
                            } else if let Some(exp_ty) = expected {
                                self.unwrap_var_use(&a.body, name, exp_ty)
                            } else {
                                None
                            };
                            res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                        } else {
                            None
                        }
                    })
                    && !self.sema.types.is_unsized(some_ty)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(some_ty)],
                        span,
                    )
                {
                    scrut_exp = Some(ot);
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(inner_ty) = arms.iter().find_map(|a| {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let PatKind::TupleStruct {
                                path: ip,
                                elems: ielems,
                                ..
                            } = &elems[0].kind
                            && ip.last().map(String::as_str) == Some("Some")
                            && ielems.len() == 1
                            && let PatKind::Ident { name, .. } = &ielems[0].kind
                        {
                            self.scan_expr_for_var_hint(name, &a.body)
                        } else {
                            None
                        }
                    })
                    && !self.sema.types.is_unsized(inner_ty)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot1) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(inner_ty)],
                        span,
                    )
                    && let Ok(ot2) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(ot1)],
                        span,
                    )
                {
                    scrut_exp = Some(ot2);
                }
                if scrut_exp.is_none()
                    && let ExprKind::Tuple(es) = &scrutinee.kind
                    && es.len() == 2
                    && arms.len() == 1
                    && let PatKind::Tuple {
                        elems: pelems,
                        rest_pos: None,
                    } = &arms[0].pat.kind
                    && pelems.len() == 2
                    && let (
                        PatKind::Ident {
                            name: lname,
                            subpat: None,
                            ..
                        },
                        PatKind::Ident {
                            name: rname,
                            subpat: None,
                            ..
                        },
                    ) = (&pelems[0].kind, &pelems[1].kind)
                    && let (
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: le,
                        },
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: re,
                        },
                    ) = (&es[0].kind, &es[1].kind)
                {
                    fn body_compares_deref_pair(e: &Expr, l: &str, r: &str) -> bool {
                        let is_deref_var = |x: &Expr, vn: &str| {
                            matches!(
                                &x.kind,
                                ExprKind::Unary { op: UnaryOp::Deref, expr: inner }
                                    if super::ast_util::is_var_path(inner, vn)
                            )
                        };
                        match &e.kind {
                            ExprKind::Binary {
                                op: BinOpKind::Eq | BinOpKind::Ne,
                                lhs,
                                rhs,
                            } => {
                                (is_deref_var(lhs, l) && is_deref_var(rhs, r))
                                    || (is_deref_var(lhs, r) && is_deref_var(rhs, l))
                            }
                            ExprKind::Unary { expr: inner, .. } => {
                                body_compares_deref_pair(inner, l, r)
                            }
                            ExprKind::Block { block, .. } => {
                                block.stmts.iter().any(|st| {
                                    matches!(&st.kind, StmtKind::Expr { expr, .. } if body_compares_deref_pair(expr, l, r))
                                }) || block
                                    .tail
                                    .as_deref()
                                    .is_some_and(|t| body_compares_deref_pair(t, l, r))
                            }
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                            } => {
                                body_compares_deref_pair(cond, l, r)
                                    || then_blk.stmts.iter().any(|st| {
                                        matches!(&st.kind, StmtKind::Expr { expr, .. } if body_compares_deref_pair(expr, l, r))
                                    })
                                    || then_blk
                                        .tail
                                        .as_deref()
                                        .is_some_and(|t| body_compares_deref_pair(t, l, r))
                                    || else_expr
                                        .as_deref()
                                        .is_some_and(|el| body_compares_deref_pair(el, l, r))
                            }
                            _ => false,
                        }
                    }
                    let l_needs = expr_needs_inference_hint(le)
                        || super::ast_util::is_bare_none_path(le)
                        || super::ast_util::is_untyped_int_expr(le);
                    let r_needs = expr_needs_inference_hint(re)
                        || super::ast_util::is_bare_none_path(re)
                        || super::ast_util::is_untyped_int_expr(re);
                    if l_needs != r_needs && body_compares_deref_pair(&arms[0].body, lname, rname) {
                        let known_expr = if r_needs { le } else { re };
                        if let Some(kt) = self.quick_infer_expr_ty(known_expr) {
                            let ref_kt = self.sema.types.intern_ref(false, kt);
                            scrut_exp = Some(self.sema.types.intern_tuple(vec![ref_kt, ref_kt]));
                        }
                    }
                }
                if scrut_exp.is_none()
                    && let ExprKind::Tuple(es) = &scrutinee.kind
                    && es.iter().any(super::ast_util::is_bare_none_path)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    let mut slot_tys: Vec<Option<TypeId>> = es
                        .iter()
                        .map(|e| {
                            if super::ast_util::is_bare_none_path(e) {
                                None
                            } else {
                                self.quick_infer_expr_ty(e)
                            }
                        })
                        .collect();
                    let mut all_ok = true;
                    for (si, e) in es.iter().enumerate() {
                        if slot_tys[si].is_some() {
                            continue;
                        }
                        if !super::ast_util::is_bare_none_path(e) {
                            all_ok = false;
                            break;
                        }
                        let inferred_inner = arms.iter().find_map(|a| {
                            let PatKind::Tuple {
                                elems: pelems,
                                rest_pos: None,
                            } = &a.pat.kind
                            else {
                                return None;
                            };
                            if pelems.len() != es.len() {
                                return None;
                            }
                            let PatKind::TupleStruct {
                                path: sp,
                                elems: se,
                                ..
                            } = &pelems[si].kind
                            else {
                                return None;
                            };
                            if sp.last().map(String::as_str) != Some("Some") || se.len() != 1 {
                                return None;
                            }
                            let PatKind::Ident {
                                name: vname,
                                subpat: None,
                                ..
                            } = &se[0].kind
                            else {
                                return None;
                            };
                            let mark = self.hint_env.len();
                            for (oi, op) in pelems.iter().enumerate() {
                                if oi != si
                                    && let Some(oty) = slot_tys[oi]
                                {
                                    self.push_pat_hint_bindings(op, oty, "");
                                }
                            }
                            let res = self.scan_expr_for_var_hint(vname, &a.body);
                            self.hint_env.truncate(mark);
                            res
                        });
                        if let Some(in_ty) = inferred_inner
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(in_ty)],
                                e.span,
                            )
                        {
                            slot_tys[si] = Some(ot);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        let tys: Vec<TypeId> = slot_tys.into_iter().flatten().collect();
                        if tys.len() == es.len() {
                            scrut_exp = Some(self.sema.types.intern_tuple(tys));
                        }
                    }
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(some_ty) = arms.iter().find_map(|a| {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let PatKind::Ident { name, .. } = &elems[0].kind
                        {
                            let res = if let ExprKind::Return { value: Some(rv) } = &a.body.kind {
                                self.unwrap_var_use(rv, name, self.ret_ty)
                            } else if let Some(exp_ty) = expected {
                                self.unwrap_var_use(&a.body, name, exp_ty)
                            } else {
                                None
                            };
                            res.or_else(|| self.scan_expr_for_var_hint(name, &a.body))
                        } else {
                            None
                        }
                    })
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(some_ty)],
                        span,
                    )
                {
                    scrut_exp = Some(ot);
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(exp_ty) = expected
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &scrutinee.kind
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    && let tpl_mod = self.sema.generic_fns[gfid.0 as usize].mod_id
                    && let decl = self.sema.generic_fns[gfid.0 as usize].decl.clone()
                    && let Some(ret_te) = &decl.ret
                    && let TypeExprKind::Tuple(ret_tup) = &ret_te.kind
                    && let Some((elem_idx, elem_ty)) = arms.iter().find_map(|a| {
                        if let PatKind::Tuple {
                            elems,
                            rest_pos: None,
                        } = &a.pat.kind
                            && elems.len() == ret_tup.len()
                        {
                            for (i, ep) in elems.iter().enumerate() {
                                if let PatKind::Ident {
                                    name, subpat: None, ..
                                } = &ep.kind
                                    && let Some(t) = self.unwrap_var_use(&a.body, name, exp_ty)
                                {
                                    return Some((i, t));
                                }
                            }
                        }
                        None
                    })
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (p, ca) in decl.params.iter().zip(cargs.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(at) = self.quick_infer_expr_ty(ca)
                        {
                            self.sema.unify_type_expr(
                                pte,
                                at,
                                &decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl_mod,
                                None,
                            );
                        }
                    }
                    self.sema.unify_type_expr(
                        &ret_tup[elem_idx],
                        elem_ty,
                        &decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl_mod,
                        None,
                    );
                    if let Some(rt) =
                        self.try_resolve_under(ret_te, tpl_mod, None, None, &inf_t, &inf_c)
                    {
                        scrut_exp = Some(rt);
                    }
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(exp_ty) = expected
                    && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
                    && let Some(some_v) = exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                    && arms.iter().any(|a| {
                        matches!(&a.pat.kind, PatKind::Ident { name, subpat: None, .. }
                            if matches!(&a.body.kind, ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && super::ast_util::is_var_path(&args[0], name)
                                    && matches!(&callee.kind, ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Some"))))
                    })
                {
                    scrut_exp = Some(some_v.fields[0].ty);
                }
                // Handle `let objs: Vec<T> = match generic_fn(...) { Ok((o, _)) => o, ... }`
                // by unifying the matched tuple element inside `decl.ret`'s `Result<(...), E>`.
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && let Some(exp_ty) = expected
                    && let ExprKind::Call { callee, .. } = &scrutinee.kind
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    if let Some(ret_te) = &tpl.decl.ret
                        && let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &ret_te.kind
                        && rsegs.last().map(String::as_str) == Some("Result")
                        && matches!(rargs.len(), 1 | 2)
                        && let GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Tuple(ret_tup),
                            ..
                        }) = &rargs[0]
                    {
                        for a in arms {
                            if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                                && path.last().map(String::as_str) == Some("Ok")
                                && elems.len() == 1
                                && let PatKind::Tuple {
                                    elems: telems,
                                    rest_pos: None,
                                } = &elems[0].kind
                                && telems.len() == ret_tup.len()
                            {
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                for (tp, rte) in telems.iter().zip(ret_tup.iter()) {
                                    if let PatKind::Ident { name, .. } = &tp.kind
                                        && let Some(ut) = self.unwrap_var_use(&a.body, name, exp_ty)
                                    {
                                        self.sema.unify_type_expr(
                                            rte,
                                            ut,
                                            &tpl.decl.generics,
                                            &mut inf_t,
                                            &mut inf_c,
                                            tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                                if !inf_t.is_empty()
                                    && let Some(rt) = self.try_resolve_under(
                                        ret_te, tpl.mod_id, None, None, &inf_t, &inf_c,
                                    )
                                {
                                    scrut_exp = Some(rt);
                                    break;
                                }
                            }
                        }
                    }
                }
                if scrut_exp.is_none()
                    && let Some(exp_ty) = expected
                    && (self.expr_has_unbound_generic_ret(scrutinee)
                        || expr_needs_inference_hint(scrutinee))
                    && let Some(sty) = arms.iter().find_map(|a| {
                        if let PatKind::Ident { name, .. } = &a.pat.kind
                            && name != "None"
                            && self
                                .sema
                                .resolve_enum_variant_path(
                                    core::slice::from_ref(name),
                                    self.mod_id,
                                    self.self_ty,
                                )
                                .is_none()
                            && self
                                .sema
                                .resolve_generic_enum_variant_path(
                                    core::slice::from_ref(name),
                                    self.mod_id,
                                )
                                .is_none()
                        {
                            self.unwrap_var_use(&a.body, name, exp_ty)
                        } else {
                            None
                        }
                    })
                {
                    scrut_exp = Some(sty);
                }
                let scrut_is_opt_combinator = matches!(
                    &scrutinee.kind,
                    ExprKind::MethodCall { method, .. }
                        if matches!(method.as_str(), "and_then" | "map" | "filter")
                );
                if scrut_exp.is_none()
                    && (self.expr_has_unbound_generic_ret(scrutinee)
                        || (scrut_needs_hint && !scrut_is_opt_combinator))
                {
                    fn infer_pat_concrete_ty(
                        this: &mut BodyChecker<'_>,
                        p: &Pat,
                    ) -> Option<TypeId> {
                        match &p.kind {
                            PatKind::TupleStruct { path: ip, .. }
                            | PatKind::Struct { path: ip, .. }
                            | PatKind::Path(ip) => this
                                .sema
                                .resolve_enum_variant_path(ip, this.mod_id, this.self_ty)
                                .map(|(et, _)| et)
                                .or_else(|| {
                                    this.sema.resolve_type_path(ip, this.mod_id, this.self_ty)
                                }),
                            PatKind::Tuple { elems, .. } if !elems.is_empty() => {
                                let mut tys = Vec::with_capacity(elems.len());
                                for el in elems {
                                    tys.push(infer_pat_concrete_ty(this, el)?);
                                }
                                Some(this.sema.types.intern_tuple(tys))
                            }
                            _ => None,
                        }
                    }
                    for a in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && elems.len() == 1
                        {
                            let outer = path.last().map(String::as_str);
                            let inner_ty = infer_pat_concrete_ty(self, &elems[0]);
                            if let Some(ity) = inner_ty {
                                if outer == Some("Ok")
                                    && let Some(res_gid) = self.sema.core_result_gid()
                                {
                                    let err_hint = if let TypeKind::Enum(ret_et) =
                                        self.sema.types.get(self.ret_ty).clone()
                                        && let Some(ev) = ret_et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    {
                                        ev.fields[0].ty
                                    } else {
                                        TY_UNIT
                                    };
                                    if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                        res_gid,
                                        vec![MonoArg::Type(ity), MonoArg::Type(err_hint)],
                                        span,
                                    ) {
                                        scrut_exp = Some(rt);
                                        break;
                                    }
                                } else if outer == Some("Some")
                                    && let Some(opt_gid) = self.sema.core_option_gid()
                                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(ity)],
                                        span,
                                    )
                                {
                                    scrut_exp = Some(ot);
                                    break;
                                }
                            }
                        }
                    }
                    if scrut_exp.is_none()
                        && let Some(opt_gid) = self.sema.core_option_gid()
                    {
                        let has_some_ident_arm = arms.iter().any(|a| {
                            matches!(
                                &a.pat.kind,
                                PatKind::TupleStruct { path, elems, .. }
                                    if path.last().map(String::as_str) == Some("Some")
                                        && elems.len() == 1
                                        && matches!(
                                            &elems[0].kind,
                                            PatKind::Ident { name, subpat: None, .. }
                                                if super::ast_util::is_var_path(&a.body, name)
                                        )
                            )
                        });
                        if has_some_ident_arm {
                            let sibling_ty = arms.iter().find_map(|a| {
                                let is_unit_or_wild =
                                    matches!(&a.pat.kind, PatKind::Wildcard | PatKind::Path(_))
                                        || matches!(
                                            &a.pat.kind,
                                            PatKind::Ident {
                                                name,
                                                subpat: None,
                                                ..
                                            } if name == "None"
                                        );
                                if !is_unit_or_wild {
                                    return None;
                                }
                                self.quick_infer_expr_ty(&a.body)
                                    .filter(|&t| t != TY_NEVER && !self.sema.types.is_unsized(t))
                            });
                            if let Some(st) = sibling_ty
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(st)],
                                    span,
                                )
                            {
                                scrut_exp = Some(ot);
                            }
                        }
                    }
                }
                if scrut_exp.is_none()
                    && let ExprKind::Tuple(scrut_es) = &scrutinee.kind
                    && scrut_es.len() >= 2
                    && let Some(exp_ty) = expected
                    && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
                    && let Some(some_v) = exp_et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                    && let TypeKind::Tuple(exp_tup) =
                        self.sema.types.get(some_v.fields[0].ty).clone()
                    && exp_tup.elems.len() == scrut_es.len()
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    for a in arms {
                        if let PatKind::Tuple { elems: pat_es, .. } = &a.pat.kind
                            && pat_es.len() == scrut_es.len()
                            && let ExprKind::Call { callee, args } = &a.body.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, .. } = &callee.kind
                            && segs.last().map(String::as_str) == Some(some_v.name.as_str())
                            && let ExprKind::Tuple(body_es) = &args[0].kind
                            && body_es.len() == scrut_es.len()
                        {
                            let mut elem_opts = Vec::with_capacity(scrut_es.len());
                            let mut ok = true;
                            for (pi, (pe, be)) in pat_es.iter().zip(body_es.iter()).enumerate() {
                                if let PatKind::TupleStruct { path, elems, .. } = &pe.kind
                                    && path.last().map(String::as_str) == Some("Some")
                                    && elems.len() == 1
                                    && let PatKind::Ident {
                                        name, subpat: None, ..
                                    } = &elems[0].kind
                                    && super::ast_util::is_var_path(be, name)
                                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(exp_tup.elems[pi])],
                                        span,
                                    )
                                {
                                    elem_opts.push(ot);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok {
                                scrut_exp = Some(self.sema.types.intern_tuple(elem_opts));
                                break;
                            }
                        }
                    }
                }
                if scrut_exp.is_none()
                    && let ExprKind::Tuple(scrut_es) = &scrutinee.kind
                    && scrut_es.len() >= 2
                    && arms.len() == 1
                    && let PatKind::Tuple {
                        elems: pat_es,
                        rest_pos: None,
                    } = &arms[0].pat.kind
                    && pat_es.len() == scrut_es.len()
                    && scrut_es.iter().any(|e| {
                        is_untyped_int_expr(e) || super::ast_util::is_untyped_float_expr(e)
                    })
                {
                    let mut elem_tys: Vec<Option<TypeId>> = scrut_es
                        .iter()
                        .map(|e| {
                            if is_untyped_int_expr(e) || super::ast_util::is_untyped_float_expr(e) {
                                None
                            } else {
                                self.quick_infer_expr_ty(e)
                            }
                        })
                        .collect();
                    let mark = self.hint_env.len();
                    for (pe, ty_opt) in pat_es.iter().zip(elem_tys.iter()) {
                        if let Some(t) = *ty_opt {
                            self.push_pat_hint_bindings(pe, t, "");
                        }
                    }
                    let mut inferred_any = false;
                    for (slot, (pe, ty_opt)) in pat_es.iter().zip(elem_tys.iter_mut()).enumerate() {
                        if ty_opt.is_none()
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pe.kind
                            && let Some(ht) = self.scan_expr_for_var_hint(bname, &arms[0].body)
                        {
                            let is_int = is_untyped_int_expr(&scrut_es[slot]);
                            let is_float = super::ast_util::is_untyped_float_expr(&scrut_es[slot]);
                            let ok = if is_int {
                                self.sema.types.is_int(ht)
                            } else if is_float {
                                self.sema.types.is_float(ht)
                            } else {
                                !self.sema.types.is_unsized(ht)
                            };
                            if ok {
                                *ty_opt = Some(ht);
                                self.hint_env.push((bname.clone(), Some(ht)));
                                inferred_any = true;
                            }
                        }
                    }
                    self.hint_env.truncate(mark);
                    if inferred_any && elem_tys.iter().all(Option::is_some) {
                        let tys: Vec<TypeId> = elem_tys.into_iter().flatten().collect();
                        scrut_exp = Some(self.sema.types.intern_tuple(tys));
                    }
                }
                if scrut_exp.is_none()
                    && let (is_try_variant, variant_expr) = {
                        let mut s = scrutinee.as_ref();
                        while let ExprKind::Block { block, .. } = &s.kind {
                            if block.stmts.is_empty()
                                && let Some(t) = block.tail.as_deref()
                            {
                                s = t;
                            } else {
                                break;
                            }
                        }
                        match &s.kind {
                            ExprKind::Try(inner) => (true, inner.as_ref()),
                            ExprKind::Match {
                                scrutinee: inner,
                                arms: inner_arms,
                            } if inner_arms.iter().any(|ia| {
                                matches!(
                                    &ia.pat.kind,
                                    PatKind::TupleStruct { path, elems, .. }
                                        if path.last().map(String::as_str) == Some("Ok")
                                            && elems.len() == 1
                                )
                            }) =>
                            {
                                (true, inner.as_ref())
                            }
                            _ => (false, s),
                        }
                    }
                    && let Some(data_expr) = match &variant_expr.kind {
                        ExprKind::Call { callee, args } if args.len() == 1 => {
                            let is_variant = matches!(
                                &callee.kind,
                                ExprKind::Path { segs, ty_args, .. }
                                    if ty_args.is_empty()
                                        && segs.last().map(String::as_str) == Some("variant")
                            );
                            is_variant.then_some(&args[0])
                        }
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } if method == "variant" && ty_args.is_empty() && args.is_empty() => {
                            Some(receiver.as_ref())
                        }
                        _ => None,
                    }
                    && let Some(data_ty) = self.quick_infer_expr_ty(data_expr)
                    && let Some(variant_ty) = self
                        .sema
                        .resolve_assoc_type(data_ty, None, "Variant")
                        .or_else(|| {
                            self.sema
                                .types
                                .deref_inner(data_ty)
                                .and_then(|d| self.sema.resolve_assoc_type(d, None, "Variant"))
                        })
                {
                    for a in arms {
                        let tuple_pat = if is_try_variant {
                            Some(&a.pat)
                        } else if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Ok")
                            && elems.len() == 1
                        {
                            Some(&elems[0])
                        } else {
                            None
                        };
                        if let Some(tp) = tuple_pat
                            && let PatKind::Tuple { elems, .. } = &tp.kind
                            && elems.len() == 2
                        {
                            let t0_opt = match &elems[0].kind {
                                PatKind::Path(ip)
                                | PatKind::TupleStruct { path: ip, .. }
                                | PatKind::Struct { path: ip, .. } => self
                                    .sema
                                    .resolve_enum_variant_path(ip, self.mod_id, self.self_ty)
                                    .map(|(et, _)| et)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(ip, self.mod_id, self.self_ty)
                                    }),
                                _ => None,
                            };
                            if let Some(t0) = t0_opt {
                                let tup_ty = self.sema.types.intern_tuple(vec![t0, variant_ty]);
                                if is_try_variant {
                                    scrut_exp = Some(tup_ty);
                                } else if let Some(res_gid) = self.sema.core_result_gid() {
                                    let err_ty = self
                                        .sema
                                        .resolve_assoc_type(data_ty, None, "Error")
                                        .or_else(|| {
                                            self.sema.types.deref_inner(data_ty).and_then(|d| {
                                                self.sema.resolve_assoc_type(d, None, "Error")
                                            })
                                        })
                                        .or_else(|| {
                                            if let TypeKind::Enum(ret_et) =
                                                self.sema.types.get(self.ret_ty)
                                            {
                                                ret_et
                                                    .variants
                                                    .iter()
                                                    .find(|v| {
                                                        v.name == "Err" && v.fields.len() == 1
                                                    })
                                                    .map(|v| v.fields[0].ty)
                                            } else {
                                                None
                                            }
                                        })
                                        .unwrap_or(TY_UNIT);
                                    if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                        res_gid,
                                        vec![MonoArg::Type(tup_ty), MonoArg::Type(err_ty)],
                                        span,
                                    ) {
                                        scrut_exp = Some(rt);
                                    }
                                }
                                break;
                            }
                        }
                    }
                }
                if scrut_exp.is_none()
                    && let ExprKind::MethodCall {
                        receiver,
                        method,
                        ty_args,
                        args: margs,
                    } = &scrutinee.kind
                    && matches!(method.as_str(), "first_chunk" | "last_chunk")
                    && ty_args.is_empty()
                    && margs.is_empty()
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    let elem_ty = self.sema.vec_elem_ty(rty).or_else(|| {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        match self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => None,
                        }
                    });
                    let chunk_len = arms.iter().find_map(|a| {
                        let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind else {
                            return None;
                        };
                        if path.last().map(String::as_str) != Some("Some") || elems.len() != 1 {
                            return None;
                        }
                        let inner_pat = match &elems[0].kind {
                            PatKind::Ref { inner, .. } => inner.as_ref(),
                            _ => &elems[0],
                        };
                        match &inner_pat.kind {
                            PatKind::Slice {
                                prefix,
                                rest: None,
                                suffix,
                            } => Some((prefix.len() + suffix.len()) as u64),
                            _ => None,
                        }
                    });
                    if let (Some(et), Some(n)) = (elem_ty, chunk_len) {
                        let arr_ty = self.sema.types.intern_array(et, n);
                        let arr_ref = self.sema.types.intern_ref(false, arr_ty);
                        if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(arr_ref)],
                            span,
                        ) {
                            scrut_exp = Some(ot);
                        }
                    }
                }
                if scrut_exp.is_none() && self.expr_has_unbound_generic_ret(scrutinee) {
                    let mut ok_ty: Option<TypeId> = None;
                    let mut err_ty: Option<TypeId> = None;
                    let mut some_ty: Option<TypeId> = None;
                    let mut has_ok_or_err = false;
                    let mut has_some = false;
                    let mut cow_borrowed_ty: Option<TypeId> = None;
                    for arm in arms {
                        let PatKind::TupleStruct {
                            path: ppath,
                            elems: pelems,
                            ..
                        } = &arm.pat.kind
                        else {
                            continue;
                        };
                        if pelems.len() != 1 {
                            continue;
                        }
                        let Some(vname) = ppath.last().map(String::as_str) else {
                            continue;
                        };
                        let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &pelems[0].kind
                        else {
                            continue;
                        };
                        let inferred = expected
                            .and_then(|exp_ty| self.unwrap_var_use(&arm.body, bname, exp_ty))
                            .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                        match vname {
                            "Ok" => {
                                has_ok_or_err = true;
                                if ok_ty.is_none() {
                                    ok_ty = inferred;
                                }
                            }
                            "Err" => {
                                has_ok_or_err = true;
                                if err_ty.is_none() {
                                    err_ty = inferred;
                                }
                            }
                            "Some" => {
                                has_some = true;
                                if some_ty.is_none() {
                                    some_ty = inferred;
                                }
                            }
                            "Borrowed" => {
                                if cow_borrowed_ty.is_none()
                                    && let Some(bt) = inferred
                                    && let Some(inner) = self.sema.types.deref_inner(bt)
                                {
                                    cow_borrowed_ty = Some(inner);
                                }
                            }
                            _ => {}
                        }
                    }
                    if has_ok_or_err
                        && let (Some(ot), Some(et)) = (ok_ty, err_ty)
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ot), MonoArg::Type(et)],
                            scrutinee.span,
                        )
                    {
                        scrut_exp = Some(rt);
                    } else if has_some
                        && !has_ok_or_err
                        && let Some(st) = some_ty
                        && let Some(ogid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(st)],
                            scrutinee.span,
                        )
                    {
                        scrut_exp = Some(ot);
                    } else if !has_ok_or_err
                        && !has_some
                        && let Some(bt) = cow_borrowed_ty
                        && let Some(cgid) = self
                            .sema
                            .core_mod_id
                            .and_then(|cm| self.sema.modules[cm].submodules.get("borrow").copied())
                            .and_then(|bm| self.sema.modules[bm].generic_types.get("Cow").copied())
                        && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                            cgid,
                            vec![MonoArg::Type(bt)],
                            scrutinee.span,
                        )
                    {
                        scrut_exp = Some(ct);
                    }
                }
                if scrut_exp.is_none()
                    && !scrut_is_opt_combinator
                    && (scrut_needs_hint || self.expr_has_unbound_generic_ret(scrutinee))
                    && let Some(exp) = expected
                    && exp != TY_UNIT
                    && arms.len() == 2
                    && arms.iter().any(|a| {
                        let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind else {
                            return false;
                        };
                        if path.last().map(String::as_str) != Some("Ok") || elems.len() != 1 {
                            return false;
                        }
                        let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                        else {
                            return false;
                        };
                        let mut tail_e = &a.body;
                        while let ExprKind::Block { block, .. } = &tail_e.kind {
                            if let Some(t) = block.tail.as_deref() {
                                tail_e = t;
                            } else {
                                break;
                            }
                        }
                        super::ast_util::expr_mentions_ident(tail_e, bname)
                    })
                    && arms.iter().any(|a| {
                        matches!(
                            &a.pat.kind,
                            PatKind::TupleStruct { path, elems, .. }
                                if path.last().map(String::as_str) == Some("Err")
                                    && elems.len() == 1
                        )
                    })
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                    && let Some(ev) = ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(exp), MonoArg::Type(ev.fields[0].ty)],
                        span,
                    )
                {
                    scrut_exp = Some(rt);
                }
                if scrut_exp.is_none()
                    && !scrut_is_opt_combinator
                    && (scrut_needs_hint || self.expr_has_unbound_generic_ret(scrutinee))
                    && let Some(exp) = expected
                    && exp != TY_UNIT
                    && arms.len() == 2
                    && !self.is_inferring_ret
                    && self.ret_ty != TY_UNIT
                {
                    let mut cf_prefix: Option<&[String]> = None;
                    let mut has_continue = false;
                    let mut has_break_ret = false;
                    for a in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                        {
                            match path.last().map(String::as_str) {
                                Some("Continue") => {
                                    let mut tail_e = &a.body;
                                    while let ExprKind::Block { block, .. } = &tail_e.kind {
                                        if let Some(t) = block.tail.as_deref() {
                                            tail_e = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if super::ast_util::is_var_path(tail_e, bname) {
                                        has_continue = true;
                                        if path.len() >= 2 {
                                            cf_prefix = Some(&path[..path.len() - 1]);
                                        }
                                    }
                                }
                                Some("Break") => {
                                    let mut tail_e = &a.body;
                                    while let ExprKind::Block { block, .. } = &tail_e.kind {
                                        if let Some(t) = block.tail.as_deref() {
                                            tail_e = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let ExprKind::Return { value: Some(rv) } = &tail_e.kind
                                        && super::ast_util::is_var_path(rv, bname)
                                    {
                                        has_break_ret = true;
                                        if cf_prefix.is_none() && path.len() >= 2 {
                                            cf_prefix = Some(&path[..path.len() - 1]);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    if has_continue
                        && has_break_ret
                        && let Some(cf_gid) = cf_prefix
                            .and_then(|p| self.sema.resolve_generic_type_path(p, self.mod_id))
                            .or_else(|| {
                                self.sema.resolve_generic_type_path(
                                    &[
                                        String::from("core"),
                                        String::from("ops"),
                                        String::from("ControlFlow"),
                                    ],
                                    self.mod_id,
                                )
                            })
                        && let Ok(cft) = self.sema.instantiate_generic_type_mono(
                            cf_gid,
                            vec![MonoArg::Type(self.ret_ty), MonoArg::Type(exp)],
                            span,
                        )
                    {
                        scrut_exp = Some(cft);
                    }
                }
                if scrut_exp.is_none()
                    && scrut_needs_hint
                    && !scrut_is_opt_combinator
                    && self.quick_infer_expr_ty(scrutinee).is_none()
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            && let Some(inner_ty) = self.scan_expr_for_var_hint(bname, &arm.body)
                            && !self.sema.types.is_unsized(inner_ty)
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(inner_ty)],
                                span,
                            )
                        {
                            scrut_exp = Some(ot);
                            break;
                        }
                    }
                }
                if scrut_exp.is_none()
                    && (scrut_needs_hint
                        || self.expr_has_unbound_generic_ret(scrutinee)
                        || matches!(
                            &scrutinee.kind,
                            ExprKind::Try(inner) if self.expr_has_unbound_generic_ret(inner)
                        ))
                {
                    fn infer_direct_pat_ty(bc: &mut BodyChecker<'_>, pat: &Pat) -> Option<TypeId> {
                        match &pat.kind {
                            PatKind::Path(segs) => bc
                                .sema
                                .resolve_enum_variant_path(segs, bc.mod_id, bc.self_ty)
                                .map(|(et, _)| et)
                                .or_else(|| bc.resolve_pat_const_path(segs).map(|(_, ty)| ty)),
                            PatKind::Struct { path, .. } => bc
                                .sema
                                .resolve_enum_variant_path(path, bc.mod_id, bc.self_ty)
                                .map(|(et, _)| et)
                                .or_else(|| bc.sema.resolve_type_path(path, bc.mod_id, bc.self_ty)),
                            PatKind::TupleStruct { path, elems, .. } => {
                                if path.last().map(String::as_str) == Some("Some")
                                    && elems.len() == 1
                                    && let Some(inner_ty) = infer_direct_pat_ty(bc, &elems[0])
                                    && !bc.sema.types.is_unsized(inner_ty)
                                    && let Some(opt_gid) = bc.sema.core_option_gid()
                                    && let Ok(ot) = bc.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(inner_ty)],
                                        pat.span,
                                    )
                                {
                                    return Some(ot);
                                }
                                bc.sema
                                    .resolve_enum_variant_path(path, bc.mod_id, bc.self_ty)
                                    .map(|(et, _)| et)
                                    .or_else(|| {
                                        bc.sema.resolve_type_path(path, bc.mod_id, bc.self_ty)
                                    })
                            }
                            PatKind::Lit(lp) => match lp {
                                LitPat::Byte(_) => Some(TY_U8),
                                LitPat::Char(_) => Some(TY_CHAR),
                                LitPat::Str(_) => Some(TY_STR_REF),
                                LitPat::Bool(_) => Some(TY_BOOL),
                                LitPat::Int {
                                    suffix: Some(suf), ..
                                } => Some(bc.sema.int_suffix_to_type(*suf)),
                                LitPat::Float {
                                    suffix: Some(FloatSuffix::F32),
                                    ..
                                } => Some(TY_F32),
                                LitPat::Float {
                                    suffix: Some(FloatSuffix::F64),
                                    ..
                                } => Some(TY_F64),
                                _ => None,
                            },
                            PatKind::Or(alts) => {
                                alts.iter().find_map(|p| infer_direct_pat_ty(bc, p))
                            }
                            PatKind::Ref { inner, mutable } => infer_direct_pat_ty(bc, inner)
                                .map(|it| bc.sema.types.intern_ref(*mutable, it)),
                            _ => None,
                        }
                    }
                    for arm in arms {
                        if let Some(pty) = infer_direct_pat_ty(self, &arm.pat) {
                            scrut_exp = Some(pty);
                            break;
                        }
                    }
                }
                if let Some(pty) = scrut_exp
                    && let ExprKind::Unary {
                        op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                        ..
                    } = &scrutinee.kind
                    && !matches!(self.sema.types.get(pty), TypeKind::Ref { .. })
                {
                    scrut_exp = Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, pty));
                }
                let hs = if scrut_exp.is_none()
                    && let ExprKind::Tuple(es) = &scrutinee.kind
                    && es.len() == 2
                    && let Some((n0, n1, arm_body)) = arms.iter().find_map(|a| {
                        let PatKind::Tuple { elems, .. } = &a.pat.kind else {
                            return None;
                        };
                        if elems.len() != 2 {
                            return None;
                        }
                        let (
                            PatKind::Ident {
                                name: p0,
                                subpat: None,
                                ..
                            },
                            PatKind::Ident {
                                name: p1,
                                subpat: None,
                                ..
                            },
                        ) = (&elems[0].kind, &elems[1].kind)
                        else {
                            return None;
                        };
                        Some((p0.as_str(), p1.as_str(), &a.body))
                    })
                    && {
                        let n0_need = expr_needs_inference_hint(&es[0]);
                        let n1_need = expr_needs_inference_hint(&es[1]);
                        n0_need || n1_need
                    } {
                    let e0_need = expr_needs_inference_hint(&es[0])
                        && self.quick_infer_expr_ty(&es[0]).is_none();
                    let e1_need = expr_needs_inference_hint(&es[1])
                        && self.quick_infer_expr_ty(&es[1]).is_none();
                    let (h0, h1) = if e0_need && !e1_need {
                        let h1 = self.check_expr(&es[1], None)?;
                        let mark = self.hint_env.len();
                        self.hint_env.push((String::from(n1), Some(h1.ty)));
                        let h0_exp = self.scan_expr_for_var_hint(n0, arm_body);
                        self.hint_env.truncate(mark);
                        let h0 = self.check_expr(&es[0], h0_exp)?;
                        (h0, h1)
                    } else {
                        let h0 = self.check_expr(&es[0], None)?;
                        let h1_exp = if e1_need {
                            let mark = self.hint_env.len();
                            self.hint_env.push((String::from(n0), Some(h0.ty)));
                            let res = self.scan_expr_for_var_hint(n1, arm_body);
                            self.hint_env.truncate(mark);
                            res
                        } else {
                            None
                        };
                        let h1 = self.check_expr(&es[1], h1_exp)?;
                        (h0, h1)
                    };
                    let tup_ty = self.sema.types.intern_tuple(vec![h0.ty, h1.ty]);
                    HirExpr {
                        kind: HirExprKind::TupleInit(vec![h0, h1]),
                        ty: tup_ty,
                        span: scrutinee.span,
                    }
                } else {
                    let scrut_exp = scrut_exp.or_else(|| {
                        // Infer missing generic param of a 2-param enum variant scrutinee
                        // (e.g. `match Right(1337u32) { Left(v) => v, Right(e) => return Right(e) }`).
                        let ExprKind::Call { callee, args } = &scrutinee.kind else {
                            return None;
                        };
                        if args.len() != 1 {
                            return None;
                        }
                        let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        else {
                            return None;
                        };
                        if !parent_ty_args.is_empty() || !ty_args.is_empty() {
                            return None;
                        }
                        let (egid, vidx) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                        let tpl = self.sema.generic_types[egid.0 as usize].clone();
                        if tpl.generics.len() != 2 {
                            return None;
                        }
                        let GenericTypeKind::Enum(ed) = &tpl.kind else {
                            return None;
                        };
                        let StructKind::Tuple(fte_list) = &ed.variants[vidx].kind else {
                            return None;
                        };
                        if fte_list.len() != 1 {
                            return None;
                        }
                        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                        if let Some(aty) = self.quick_infer_expr_ty(&args[0]) {
                            self.sema.unify_type_expr(
                                &fte_list[0].ty,
                                aty,
                                &tpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                        for arm in arms {
                            let PatKind::TupleStruct {
                                path: ppath,
                                elems: pelems,
                                ..
                            } = &arm.pat.kind
                            else {
                                continue;
                            };
                            if pelems.len() != 1 {
                                continue;
                            }
                            let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pelems[0].kind
                            else {
                                continue;
                            };
                            let Some(avname) = ppath.last() else {
                                continue;
                            };
                            let Some(avar) = ed.variants.iter().find(|v| v.name == *avname) else {
                                continue;
                            };
                            let StructKind::Tuple(aftes) = &avar.kind else {
                                continue;
                            };
                            if aftes.len() != 1 {
                                continue;
                            }
                            if let Some(exp_ty) = expected
                                && let Some(bt) = self.unwrap_var_use(&arm.body, bname, exp_ty)
                            {
                                self.sema.unify_type_expr(
                                    &aftes[0].ty,
                                    bt,
                                    &tpl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if inf_types.len() == 2
                            && let (
                                GenericParam::Type { name: g0, .. },
                                GenericParam::Type { name: g1, .. },
                            ) = (&tpl.generics[0], &tpl.generics[1])
                            && let (Some(&t0), Some(&t1)) =
                                (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                        {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    egid,
                                    vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                                    scrutinee.span,
                                )
                                .ok();
                        }
                        None
                    });
                    let prev_try_err = self.try_err_hint;
                    if scrut_exp.is_none()
                        && arms.iter().any(|a| {
                            matches!(
                                &a.pat.kind,
                                PatKind::TupleStruct { path, elems, .. }
                                    if path.last().map(String::as_str) == Some("Err")
                                        && elems.len() == 1
                            ) && matches!(&a.body.kind, ExprKind::Return { value: Some(_) })
                        })
                        && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                        && let Some(ev) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        self.try_err_hint = Some(ev.fields[0].ty);
                    }
                    let scrut_exp = if scrut_exp.is_none()
                        && let Some(exp_ty) = expected
                        && matches!(self.sema.types.get(exp_ty), TypeKind::Tuple(_))
                        && arms.iter().any(|a| {
                            if let (
                                PatKind::Tuple {
                                    elems: pe,
                                    rest_pos: None,
                                },
                                ExprKind::Tuple(ee),
                            ) = (&a.pat.kind, &a.body.kind)
                                && pe.len() == ee.len()
                                && !pe.is_empty()
                            {
                                pe.iter().zip(ee.iter()).all(|(p, e)| {
                                    matches!(
                                        &p.kind,
                                        PatKind::Ident { name, subpat: None, .. }
                                            if super::ast_util::is_var_path(e, name)
                                    )
                                })
                            } else {
                                false
                            }
                        }) {
                        Some(exp_ty)
                    } else {
                        scrut_exp
                    };
                    let scrut_exp = if scrut_exp.is_none()
                        && let Some(exp_ty) = expected
                        && !self.sema.types.is_unsized(exp_ty)
                        && arms.len() == 1
                        && let PatKind::Or(alts) = &arms[0].pat.kind
                        && alts.len() == 2
                        && let (
                            PatKind::TupleStruct {
                                path: p0,
                                elems: e0,
                                ..
                            },
                            PatKind::TupleStruct {
                                path: p1,
                                elems: e1,
                                ..
                            },
                        ) = (&alts[0].kind, &alts[1].kind)
                        && e0.len() == 1
                        && e1.len() == 1
                        && let (
                            PatKind::Ident {
                                name: n0,
                                subpat: None,
                                ..
                            },
                            PatKind::Ident {
                                name: n1,
                                subpat: None,
                                ..
                            },
                        ) = (&e0[0].kind, &e1[0].kind)
                        && n0 == n1
                        && super::ast_util::is_var_path(&arms[0].body, n0)
                        && let Some(target_gid) =
                            match (p0.last().map(String::as_str), p1.last().map(String::as_str)) {
                                (Some("Ok"), Some("Err")) | (Some("Err"), Some("Ok")) => {
                                    self.sema.core_result_gid()
                                }
                                (Some("Break"), Some("Continue"))
                                | (Some("Continue"), Some("Break")) => self
                                    .sema
                                    .core_mod_id
                                    .and_then(|cm| {
                                        self.sema.modules[cm].submodules.get("ops").copied()
                                    })
                                    .and_then(|om| {
                                        self.sema.modules[om]
                                            .generic_types
                                            .get("ControlFlow")
                                            .copied()
                                    }),
                                _ => None,
                            } {
                        self.sema
                            .instantiate_generic_type_mono(
                                target_gid,
                                vec![MonoArg::Type(exp_ty), MonoArg::Type(exp_ty)],
                                scrutinee.span,
                            )
                            .ok()
                    } else {
                        scrut_exp
                    };
                    let prev_prov_err = self.provisional_result_err;
                    if scrut_exp.is_none()
                        && self.provisional_result_err.is_none()
                        && {
                            let mut cur = scrutinee.as_ref();
                            while let ExprKind::Block { block, .. } = &cur.kind {
                                if block.stmts.is_empty()
                                    && let Some(t) = block.tail.as_deref()
                                {
                                    cur = t;
                                } else {
                                    break;
                                }
                            }
                            matches!(
                                &cur.kind,
                                ExprKind::Call { callee, args }
                                    if args.is_empty()
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Closure { params, ret: None, .. }
                                                if params.is_empty()
                                        )
                            )
                        }
                        && let Some(outer_err) = expected
                            .or((!self.is_inferring_ret).then_some(self.ret_ty))
                            .and_then(|et| {
                                let TypeKind::Enum(en) = self.sema.types.get(et) else {
                                    return None;
                                };
                                en.variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)
                            })
                        && arms.iter().any(|a| {
                            if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                                && path.last().map(String::as_str) == Some("Err")
                                && elems.len() == 1
                                && let PatKind::Ident {
                                    name: ename,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                            {
                                fn tail_returns_err_var(e: &Expr, vname: &str) -> bool {
                                    match &e.kind {
                                        ExprKind::Block { block, .. } => block
                                            .tail
                                            .as_deref()
                                            .is_some_and(|t| tail_returns_err_var(t, vname)),
                                        ExprKind::Return { value: Some(rv) } => {
                                            tail_returns_err_var(rv, vname)
                                        }
                                        ExprKind::Call { callee, args } if args.len() == 1 => {
                                            matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if segs.last().map(String::as_str) == Some("Err")
                                            ) && (super::ast_util::is_var_path(&args[0], vname)
                                                || matches!(
                                                    &args[0].kind,
                                                    ExprKind::MethodCall { receiver, method, args: ma, .. }
                                                        if method == "into"
                                                            && ma.is_empty()
                                                            && super::ast_util::is_var_path(receiver, vname)
                                                ))
                                        }
                                        _ => false,
                                    }
                                }
                                tail_returns_err_var(&a.body, ename)
                            } else {
                                false
                            }
                        })
                    {
                        self.provisional_result_err = Some(outer_err);
                        if self.try_err_hint.is_none() {
                            self.try_err_hint = Some(outer_err);
                        }
                    }
                    let res = self.check_expr(scrutinee, scrut_exp);
                    self.provisional_result_err = prev_prov_err;
                    self.try_err_hint = prev_try_err;
                    res?
                };
                let hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
                let sty = hs.ty;
                let mut hir_arms = Vec::with_capacity(arms.len());
                fn is_untyped_arm_expr(e: &Expr) -> bool {
                    if is_untyped_int_expr(e) || is_untyped_float_expr(e) || is_bare_none_path(e) {
                        return true;
                    }
                    match &e.kind {
                        ExprKind::Call { callee, args } => {
                            if args.len() == 1
                                && let ExprKind::Path { segs, .. } = &callee.kind
                            {
                                if matches!(
                                    segs.last().map(String::as_str),
                                    Some("Some" | "Ok" | "Err")
                                ) {
                                    return is_untyped_arm_expr(&args[0]);
                                }
                                if segs.len() >= 2
                                    && segs[segs.len() - 2] == "Cow"
                                    && segs.last().map(String::as_str) == Some("Owned")
                                {
                                    return true;
                                }
                            }
                            args.iter().any(is_bare_none_path)
                        }
                        ExprKind::MethodCall { method, args, .. }
                            if method == "then_some" && args.len() == 1 =>
                        {
                            is_untyped_arm_expr(&args[0])
                        }
                        ExprKind::MethodCall { args, .. } if args.iter().any(is_bare_none_path) => {
                            true
                        }
                        ExprKind::Tuple(es) => es.iter().any(is_untyped_arm_expr),
                        ExprKind::Array(es) => es.is_empty() || es.iter().all(is_untyped_arm_expr),
                        ExprKind::MethodCall { receiver, .. } => {
                            let mut root = receiver.as_ref();
                            while let ExprKind::MethodCall { receiver: r, .. } = &root.kind {
                                root = r;
                            }
                            matches!(&root.kind, ExprKind::Array(es) if es.is_empty())
                        }
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().is_some_and(is_untyped_arm_expr)
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        }
                        | ExprKind::IfLet {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            fn is_div_e(e: &Expr) -> bool {
                                match &e.kind {
                                    ExprKind::Return { .. }
                                    | ExprKind::Break { .. }
                                    | ExprKind::Continue { .. }
                                    | ExprKind::Panic { .. } => true,
                                    ExprKind::Block { block, .. } => block
                                        .tail
                                        .as_deref()
                                        .is_some_and(is_div_e)
                                        || (block.tail.is_none()
                                            && block.stmts.last().is_some_and(|st| {
                                                matches!(&st.kind, StmtKind::Expr { expr: se, .. } if is_div_e(se))
                                            })),
                                    _ => false,
                                }
                            }
                            let then_div = then_blk
                                .tail
                                .as_deref()
                                .is_some_and(is_div_e)
                                || (then_blk.tail.is_none()
                                    && then_blk.stmts.last().is_some_and(|st| {
                                        matches!(&st.kind, StmtKind::Expr { expr: se, .. } if is_div_e(se))
                                    }));
                            let then_u = then_blk.tail.as_deref().is_some_and(is_untyped_arm_expr);
                            let else_div = else_expr.as_deref().is_some_and(is_div_e);
                            let else_u = else_expr.as_deref().is_none_or(is_untyped_arm_expr);
                            (then_u && (else_u || else_div)) || (then_div && else_u && !else_div)
                        }
                        _ => false,
                    }
                }
                // If `expected` came from a `*v` deref hint (`Result<&U, E>`) on a
                // `ready!(e)` match whose scrutinee resolved to `Poll<Result<Box<U>, E>>`,
                // let the match yield the actual `Result<Box<U>, E>` rather than coercing to `&U`.
                let effective_expected = expected.map(|exp_ty| {
                    if let TypeKind::Enum(poll_et) = self.sema.types.get(sty).clone()
                        && poll_et.variants.iter().any(|v| v.name == "Pending")
                        && let Some(ready_v) = poll_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ready" && v.fields.len() == 1)
                    {
                        let r_inner = ready_v.fields[0].ty;
                        if r_inner != exp_ty
                            && let (Some((rg1, ra1)), Some((rg2, ra2))) = (
                                self.sema.mono_type_origin.get(&r_inner).cloned(),
                                self.sema.mono_type_origin.get(&exp_ty).cloned(),
                            )
                            && rg1 == rg2
                            && ra1.len() == 2
                            && ra2.len() == 2
                            && let (MonoArg::Type(ok1), MonoArg::Type(ok2)) = (&ra1[0], &ra2[0])
                            && let Some(box_in) = self.sema.box_inner_ty(*ok1)
                            && self.sema.types.deref_inner(*ok2) == Some(box_in)
                        {
                            return r_inner;
                        }
                    }
                    exp_ty
                });
                let effective_expected = effective_expected.filter(|&exp_ty| {
                    let is_opt_exp = self
                        .sema
                        .mono_type_origin
                        .get(&exp_ty)
                        .is_some_and(|&(og, _)| Some(og) == self.sema.core_option_gid());
                    if is_opt_exp || arms.is_empty() {
                        return true;
                    }
                    let all_opt_arms = arms.iter().all(|a| {
                        is_bare_none_path(&a.body)
                            || matches!(
                                &a.body.kind,
                                ExprKind::Call { callee, args }
                                    if args.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.last().map(String::as_str) == Some("Some")
                                        )
                            )
                    });
                    !all_opt_arms
                });
                let mut res_ty: Option<TypeId> = effective_expected.or_else(|| {
                    // Before checking arms left-to-right (where an arm constructing a 1-param
                    // generic enum with a default type param like `MaybeType<T = ValType>::UnknownRef`
                    // would eagerly fill the default), scan all arms for a constraining variant
                    // (e.g. `MaybeType::Known(ref_ty)` -> `MaybeType<RefType>`).
                    if arms.len() >= 2 {
                        let mut common_egid: Option<GenericTypeId> = None;
                        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                        for a in arms {
                            let (blk_opt, tail_e) = match &a.body.kind {
                                ExprKind::Block { block, .. } => {
                                    let Some(t) = block.tail.as_deref() else {
                                        continue;
                                    };
                                    (Some(block), t)
                                }
                                _ => (None, &a.body),
                            };
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&a.pat, sty, "");
                            if let Some(b) = blk_opt {
                                for st in &b.stmts {
                                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref()
                                                    .and_then(|ie| self.quick_infer_expr_ty(ie))
                                            });
                                        if let Some(bt) = bty {
                                            self.push_pat_hint_bindings(pat, bt, "");
                                        } else {
                                            self.push_pat_shadow_none(pat, "");
                                        }
                                    }
                                }
                            }
                            if let ExprKind::Call {
                                callee,
                                args: cargs,
                            } = &tail_e.kind
                                && cargs.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && let Some((egid, vidx)) = self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                                && common_egid.is_none_or(|g| g == egid)
                            {
                                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                                if tpl.generics.len() == 1
                                    && matches!(
                                        &tpl.generics[0],
                                        GenericParam::Type {
                                            default: Some(_),
                                            ..
                                        }
                                    )
                                    && let GenericTypeKind::Enum(ed) = &tpl.kind
                                    && let StructKind::Tuple(fte_list) = &ed.variants[vidx].kind
                                    && fte_list.len() == 1
                                {
                                    common_egid = Some(egid);
                                    if let Some(aty) = self.quick_infer_expr_ty_ex(&cargs[0], true)
                                        && aty != TY_NEVER
                                    {
                                        self.sema.unify_type_expr(
                                            &fte_list[0].ty,
                                            aty,
                                            &tpl.generics,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                            }
                            self.hint_env.truncate(mark);
                        }
                        if let Some(egid) = common_egid {
                            let tpl = &self.sema.generic_types[egid.0 as usize];
                            if let GenericParam::Type { name: g0, .. } = &tpl.generics[0]
                                && let Some(&t0) = inf_types.get(g0.as_str())
                                && let Ok(inst) = self.sema.instantiate_generic_type_mono(
                                    egid,
                                    vec![MonoArg::Type(t0)],
                                    span,
                                )
                            {
                                return Some(inst);
                            }
                        }
                    }
                    for a in arms {
                        let allow_quick = matches!(
                            &a.body.kind,
                            ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if segs.len() >= 2
                                                && segs[segs.len() - 2] == "Cow"
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("Borrowed" | "Owned" | "from")
                                                )
                                    )
                        ) || matches!(
                            &a.body.kind,
                            ExprKind::MethodCall { method, args, .. }
                                if method == "map_or" && args.len() == 2
                        );
                        if is_untyped_arm_expr(&a.body)
                            || (!allow_quick && self.expr_has_unbound_generic_ret(&a.body))
                        {
                            continue;
                        }
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&a.pat, sty, "");
                        let cand = self.quick_infer_expr_ty(&a.body);
                        self.hint_env.truncate(mark);
                        if let Some(t) = cand
                            && t != TY_NEVER
                        {
                            return Some(t);
                        }
                    }
                    None
                });
                if res_ty.is_none()
                    && arms.len() >= 2
                    && arms.iter().any(|a| {
                        let tail = match &a.body.kind {
                            ExprKind::Block { block, .. } => {
                                block.tail.as_deref().unwrap_or(&a.body)
                            }
                            _ => &a.body,
                        };
                        is_bare_none_path(tail)
                    })
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    for a in arms {
                        let tail = match &a.body.kind {
                            ExprKind::Block { block, .. } => {
                                block.tail.as_deref().unwrap_or(&a.body)
                            }
                            _ => &a.body,
                        };
                        if let ExprKind::MethodCall {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } = &tail.kind
                            && method == "into"
                            && ty_args.is_empty()
                            && args.is_empty()
                        {
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&a.pat, sty, "");
                            let rty = self.quick_infer_expr_ty(receiver);
                            self.hint_env.truncate(mark);
                            if let Some(t) = rty
                                && t != TY_NEVER
                                && !self.sema.types.is_unsized(t)
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(t)],
                                    span,
                                )
                            {
                                res_ty = Some(ot);
                                break;
                            }
                        }
                    }
                }
                // Combine partial 2-param generic enum variants across match arms
                // (e.g. `Ok(a)` + `Err(b)` -> `Result<A, B>`, including inside blocks
                // and tuple elements like `(op, lhs, Ok(rhs))` + `(op, lhs, Err(imm))`).
                if res_ty.is_none() && arms.len() >= 2 {
                    let push_block_lets = |this: &mut Self, b: &Block| {
                        for st in &b.stmts {
                            if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                let bty = ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| this.quick_infer_expr_ty(ie))
                                    });
                                if let Some(bt) = bty {
                                    this.push_pat_hint_bindings(pat, bt, "");
                                } else {
                                    this.push_pat_shadow_none(pat, "");
                                }
                            }
                        }
                    };
                    let combine_2param_exprs = |this: &mut Self,
                                                items: &[(&Pat, Option<&Block>, &Expr)]|
                     -> Option<TypeId> {
                        let mut common_egid: Option<GenericTypeId> = None;
                        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                        let mut never_unifies: Vec<(GenericTypeId, TypeExpr)> = Vec::new();
                        for &(pat, blk_opt, expr_item) in items {
                            let mark = this.hint_env.len();
                            this.push_pat_hint_bindings(pat, sty, "");
                            if let Some(b) = blk_opt {
                                push_block_lets(this, b);
                            }
                            if let ExprKind::Call {
                                callee,
                                args: cargs,
                            } = &expr_item.kind
                                && cargs.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && let Some((egid, vidx)) = this
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, this.mod_id)
                            {
                                if common_egid.is_none_or(|g| g == egid) {
                                    let tpl = this.sema.generic_types[egid.0 as usize].clone();
                                    if tpl.generics.len() == 2
                                        && let GenericTypeKind::Enum(ed) = &tpl.kind
                                        && let StructKind::Tuple(fte_list) = &ed.variants[vidx].kind
                                        && fte_list.len() == 1
                                        && let Some(aty) =
                                            this.quick_infer_expr_ty_ex(&cargs[0], true)
                                    {
                                        common_egid = Some(egid);
                                        if aty == TY_NEVER {
                                            never_unifies.push((egid, fte_list[0].ty.clone()));
                                        } else {
                                            this.sema.unify_type_expr(
                                                &fte_list[0].ty,
                                                aty,
                                                &tpl.generics,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                tpl.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                            } else if let Some(cty) = this.quick_infer_expr_ty(expr_item)
                                && let Some((ogid, margs)) =
                                    this.sema.mono_type_origin.get(&cty).cloned()
                                && margs.len() == 2
                                && common_egid.is_none_or(|g| g == ogid)
                            {
                                let tpl = &this.sema.generic_types[ogid.0 as usize];
                                if tpl.generics.len() == 2 {
                                    common_egid = Some(ogid);
                                    for (gp, ma) in tpl.generics.iter().zip(margs.iter()) {
                                        if let (
                                            GenericParam::Type { name, .. },
                                            MonoArg::Type(mt),
                                        ) = (gp, ma)
                                        {
                                            inf_types.entry(name.clone()).or_insert(*mt);
                                        }
                                    }
                                }
                            }
                            this.hint_env.truncate(mark);
                        }
                        let egid = common_egid?;
                        if inf_types.len() < 2 && !never_unifies.is_empty() {
                            let tpl = this.sema.generic_types[egid.0 as usize].clone();
                            for (negid, fte) in never_unifies {
                                if negid == egid {
                                    this.sema.unify_type_expr_allow_never(
                                        &fte,
                                        TY_NEVER,
                                        &tpl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                        if inf_types.len() == 1
                            && Some(egid) == this.sema.core_result_gid()
                            && let Some((g0, g1)) = match (
                                &this.sema.generic_types[egid.0 as usize].generics[0],
                                &this.sema.generic_types[egid.0 as usize].generics[1],
                            ) {
                                (
                                    GenericParam::Type { name: g0, .. },
                                    GenericParam::Type { name: g1, .. },
                                ) => Some((g0.clone(), g1.clone())),
                                _ => None,
                            }
                        {
                            if !inf_types.contains_key(g0.as_str())
                                && let Some(ok_t) = this.try_ok_hint.or(this.provisional_result_ok)
                            {
                                inf_types.insert(g0, ok_t);
                            } else if let Some(&ok_t) = inf_types.get(g0.as_str())
                                && !inf_types.contains_key(g1.as_str())
                            {
                                let has_ctx_arm = items.iter().any(|&(_, _, expr_item)| {
                                    matches!(
                                        &expr_item.kind,
                                        ExprKind::MethodCall { method, .. }
                                            if matches!(method.as_str(), "context" | "with_context")
                                    )
                                });
                                if has_ctx_arm {
                                    let mut in_scope_tids: Vec<TraitId> = Vec::new();
                                    let mut cur_m = Some(this.mod_id);
                                    while let Some(mid) = cur_m {
                                        for &tid in this.sema.modules[mid].traits.values() {
                                            if !in_scope_tids.contains(&tid) {
                                                in_scope_tids.push(tid);
                                            }
                                        }
                                        cur_m = this.sema.modules[mid].parent;
                                    }
                                    'ctx_tr: for tid in in_scope_tids {
                                        let tr = this.sema.traits[tid.0 as usize].clone();
                                        for it in &tr.decl.items {
                                            if let TraitItem::Fn(fd) = it
                                                && matches!(
                                                    fd.name.as_str(),
                                                    "context" | "with_context"
                                                )
                                                && let Some(ref ret_te) = fd.ret
                                            {
                                                let (exp_mod, exp_ret) = this
                                                    .expand_type_alias_for_unify(
                                                        tr.mod_id,
                                                        ret_te.clone(),
                                                    );
                                                if let TypeExprKind::Path { segs, args: rargs } =
                                                    &exp_ret.kind
                                                    && rargs.len() == 2
                                                    && let GenericArg::Type(err_te) = &rargs[1]
                                                    && this
                                                        .sema
                                                        .resolve_generic_type_path(segs, exp_mod)
                                                        .map(|g| this.unwrap_generic_type_alias(g))
                                                        == Some(egid)
                                                    && let Ok(err_t) = this
                                                        .sema
                                                        .resolve_type(err_te, exp_mod, None)
                                                {
                                                    inf_types.insert(g1, err_t);
                                                    break 'ctx_tr;
                                                }
                                            }
                                        }
                                    }
                                    let _ = ok_t;
                                }
                            }
                        }
                        if inf_types.len() != 2 {
                            return None;
                        }
                        let tpl = &this.sema.generic_types[egid.0 as usize];
                        if let (
                            GenericParam::Type { name: g0, .. },
                            GenericParam::Type { name: g1, .. },
                        ) = (&tpl.generics[0], &tpl.generics[1])
                            && let (Some(&t0), Some(&t1)) =
                                (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                        {
                            this.sema
                                .instantiate_generic_type_mono(
                                    egid,
                                    vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                                    span,
                                )
                                .ok()
                        } else {
                            None
                        }
                    };
                    fn collect_match_arm_exprs<'b>(
                        pat: &'b Pat,
                        blk_opt: Option<&'b Block>,
                        e: &'b Expr,
                        is_inferring_ret: bool,
                        out: &mut Vec<(&'b Pat, Option<&'b Block>, &'b Expr)>,
                        depth: usize,
                    ) {
                        if depth >= 4 {
                            out.push((pat, blk_opt, e));
                            return;
                        }
                        match &e.kind {
                            ExprKind::Block { block, .. } => {
                                if let Some(t) = block.tail.as_deref() {
                                    collect_match_arm_exprs(
                                        pat,
                                        Some(block),
                                        t,
                                        is_inferring_ret,
                                        out,
                                        depth + 1,
                                    );
                                } else if is_inferring_ret
                                    && let Some(Stmt {
                                        kind: StmtKind::Expr { expr: last_e, .. },
                                        ..
                                    }) = block.stmts.last()
                                    && let ExprKind::Return { value: Some(rv) } = &last_e.kind
                                {
                                    out.push((pat, Some(block), rv.as_ref()));
                                }
                            }
                            ExprKind::Match {
                                arms: inner_arms, ..
                            } => {
                                for ia in inner_arms {
                                    collect_match_arm_exprs(
                                        pat,
                                        blk_opt,
                                        &ia.body,
                                        is_inferring_ret,
                                        out,
                                        depth + 1,
                                    );
                                }
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr: Some(ee),
                                ..
                            }
                            | ExprKind::IfLet {
                                then_blk,
                                else_expr: Some(ee),
                                ..
                            } => {
                                if let Some(t) = then_blk.tail.as_deref() {
                                    collect_match_arm_exprs(
                                        pat,
                                        Some(then_blk),
                                        t,
                                        is_inferring_ret,
                                        out,
                                        depth + 1,
                                    );
                                }
                                collect_match_arm_exprs(
                                    pat,
                                    blk_opt,
                                    ee,
                                    is_inferring_ret,
                                    out,
                                    depth + 1,
                                );
                            }
                            ExprKind::Return { value: Some(rv) } if is_inferring_ret => {
                                out.push((pat, blk_opt, rv.as_ref()));
                            }
                            ExprKind::Return { .. }
                            | ExprKind::Break { .. }
                            | ExprKind::Continue { .. } => {}
                            _ => out.push((pat, blk_opt, e)),
                        }
                    }
                    let mut unwrapped_arms: Vec<(&Pat, Option<&Block>, &Expr)> = Vec::new();
                    for a in arms {
                        collect_match_arm_exprs(
                            &a.pat,
                            None,
                            &a.body,
                            self.is_inferring_ret,
                            &mut unwrapped_arms,
                            0,
                        );
                    }
                    res_ty = combine_2param_exprs(self, &unwrapped_arms)
                        .or_else(|| {
                            // Combine 1-param enum wrappers around 2-param enums across arms,
                            // e.g. `Some(Ok(a))` + `Some(Err(e))` + `None` -> `Option<Result<A, E>>`
                            // or `Poll::Ready(Ok(v))` + `Poll::Pending` + `Poll::Ready(Err(e))`.
                            let mut wrapped_inners: Vec<(&Pat, Option<&Block>, &Expr)> = Vec::new();
                            let mut outer_egid: Option<GenericTypeId> = None;
                            let mut all_ok = !unwrapped_arms.is_empty();
                            for &(p, b, e) in &unwrapped_arms {
                                if is_bare_none_path(e)
                                    && let Some(opt_gid) = self.sema.core_option_gid()
                                    && outer_egid.is_none_or(|g| g == opt_gid)
                                {
                                    outer_egid = Some(opt_gid);
                                    continue;
                                }
                                if let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &e.kind
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && let Some((egid, vidx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    && outer_egid.is_none_or(|g| g == egid)
                                {
                                    let tpl = &self.sema.generic_types[egid.0 as usize];
                                    if tpl.generics.len() == 1
                                        && let GenericTypeKind::Enum(ed) = &tpl.kind
                                        && matches!(ed.variants[vidx].kind, StructKind::Unit)
                                    {
                                        outer_egid = Some(egid);
                                        continue;
                                    }
                                }
                                if let ExprKind::Call { callee, args } = &e.kind
                                    && args.len() == 1
                                    && let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &callee.kind
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && let Some((egid, vidx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    && outer_egid.is_none_or(|g| g == egid)
                                {
                                    let tpl = &self.sema.generic_types[egid.0 as usize];
                                    if tpl.generics.len() == 1
                                        && let GenericTypeKind::Enum(ed) = &tpl.kind
                                        && let StructKind::Tuple(fs) = &ed.variants[vidx].kind
                                        && fs.len() == 1
                                    {
                                        outer_egid = Some(egid);
                                        wrapped_inners.push((p, b, &args[0]));
                                        continue;
                                    }
                                }
                                all_ok = false;
                                break;
                            }
                            if all_ok
                                && !wrapped_inners.is_empty()
                                && let Some(egid) = outer_egid
                                && let Some(inner_res) = combine_2param_exprs(self, &wrapped_inners)
                            {
                                self.sema
                                    .instantiate_generic_type_mono(
                                        egid,
                                        vec![MonoArg::Type(inner_res)],
                                        span,
                                    )
                                    .ok()
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            self.infer_collect_vs_empty_match_ty(&unwrapped_arms, sty, span)
                        });
                    if res_ty.is_none()
                        && let Some(tup_len) = unwrapped_arms.iter().find_map(|(_, _, e)| {
                            if let ExprKind::Tuple(es) = &e.kind {
                                Some(es.len())
                            } else {
                                None
                            }
                        })
                        && tup_len >= 2
                        && unwrapped_arms.iter().all(|(_, _, e)| {
                            matches!(&e.kind, ExprKind::Tuple(es) if es.len() == tup_len)
                        })
                    {
                        let mut elem_tys = Vec::with_capacity(tup_len);
                        let mut all_ok = true;
                        for idx in 0..tup_len {
                            let col: Vec<(&Pat, Option<&Block>, &Expr)> = unwrapped_arms
                                .iter()
                                .map(|&(p, b, e)| {
                                    let ExprKind::Tuple(es) = &e.kind else {
                                        unreachable!()
                                    };
                                    (p, b, &es[idx])
                                })
                                .collect();
                            let ety = col
                                .iter()
                                .find_map(|&(p, b, e)| {
                                    if is_untyped_arm_expr(e) {
                                        return None;
                                    }
                                    let mark = self.hint_env.len();
                                    self.push_pat_hint_bindings(p, sty, "");
                                    if let Some(blk) = b {
                                        push_block_lets(self, blk);
                                    }
                                    let t = self.quick_infer_expr_ty(e);
                                    self.hint_env.truncate(mark);
                                    t
                                })
                                .or_else(|| combine_2param_exprs(self, &col))
                                .or_else(|| self.infer_collect_vs_empty_match_ty(&col, sty, span));
                            if let Some(mut t) = ety {
                                if let TypeKind::Ref {
                                    mutable: true,
                                    inner,
                                } = *self.sema.types.get(t)
                                    && col.iter().any(|(_, _, ce)| {
                                        matches!(
                                            ce.kind,
                                            ExprKind::Unary {
                                                op: UnaryOp::AddrOf,
                                                ..
                                            }
                                        )
                                    })
                                {
                                    t = self.sema.types.intern_ref(false, inner);
                                }
                                elem_tys.push(t);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            res_ty = Some(self.sema.types.intern_tuple(elem_tys));
                        }
                    }
                }
                // In `-> Result<impl Trait, Error>` functions, infer `Ok(v)` arm type
                // before checking an earlier `None => Err(...)` arm.
                if res_ty.is_none()
                    && let Some((pr_mod, pr, pr_subst)) = self.partial_rpit_ret.clone()
                    && let TypeExprKind::Path { segs, args } = &pr.kind
                    && segs.last().map(String::as_str) == Some("Result")
                    && args.len() == 2
                    && let GenericArg::Type(err_te) = &args[1]
                    && !type_expr_has_infer(err_te)
                    && let Ok(err_ty) = {
                        if let Some(sub) = pr_subst {
                            self.sema.push_subst(sub);
                            let r = self.sema.resolve_type(err_te, pr_mod, self.self_ty);
                            self.sema.pop_subst();
                            r
                        } else {
                            self.sema.resolve_type(err_te, pr_mod, self.self_ty)
                        }
                    }
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let ok_arm_ty = arms.iter().find_map(|a| {
                        if let ExprKind::Call {
                            callee,
                            args: cargs,
                        } = &a.body.kind
                            && cargs.len() == 1
                            && let ExprKind::Path { segs: csegs, .. } = &callee.kind
                            && csegs.last().map(String::as_str) == Some("Ok")
                        {
                            self.quick_infer_expr_ty(&cargs[0])
                        } else {
                            None
                        }
                    });
                    if let Some(ok_ty) = ok_arm_ty
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                            span,
                        )
                    {
                        res_ty = Some(rt);
                    }
                }
                fn is_deferred_err_arm(body: &Expr) -> bool {
                    match &body.kind {
                        ExprKind::Path { segs, .. }
                            if segs.last().map(String::as_str) == Some("None") =>
                        {
                            true
                        }
                        ExprKind::Call {
                            callee,
                            args: cargs,
                        } if cargs.len() == 1 => {
                            matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Err")
                            )
                        }
                        ExprKind::Tuple(es) => es.iter().any(is_deferred_err_arm),
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().is_some_and(is_deferred_err_arm)
                        }
                        ExprKind::MethodCall { method, args, .. }
                            if method == "then" && args.len() == 1 =>
                        {
                            matches!(
                                &args[0].kind,
                                ExprKind::Closure { body, .. } if is_deferred_err_arm(body)
                            )
                        }
                        ExprKind::MethodCall { method, args, .. }
                            if method == "then_some" && args.len() == 1 =>
                        {
                            is_deferred_err_arm(&args[0])
                        }
                        _ => false,
                    }
                }
                fn is_deferred_ok_arm(body: &Expr) -> bool {
                    match &body.kind {
                        ExprKind::Call {
                            callee,
                            args: cargs,
                        } if cargs.len() == 1 => {
                            matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Ok")
                            )
                        }
                        ExprKind::Tuple(es) => es.iter().any(is_deferred_ok_arm),
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().is_some_and(is_deferred_ok_arm)
                        }
                        ExprKind::MethodCall { method, args, .. }
                            if method == "then" && args.len() == 1 =>
                        {
                            matches!(
                                &args[0].kind,
                                ExprKind::Closure { body, .. } if is_deferred_ok_arm(body)
                            )
                        }
                        ExprKind::MethodCall { method, args, .. }
                            if method == "then_some" && args.len() == 1 =>
                        {
                            is_deferred_ok_arm(&args[0])
                        }
                        _ => false,
                    }
                }
                fn is_fully_untyped_arm_expr(e: &Expr) -> bool {
                    if is_untyped_int_expr(e) || is_untyped_float_expr(e) || is_bare_none_path(e) {
                        return true;
                    }
                    match &e.kind {
                        ExprKind::Tuple(es) => {
                            !es.is_empty() && es.iter().all(is_fully_untyped_arm_expr)
                        }
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().is_some_and(is_fully_untyped_arm_expr)
                        }
                        ExprKind::Call { callee, args } if args.len() == 1 => {
                            matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(
                                        segs.last().map(String::as_str),
                                        Some("Some" | "Ok" | "Err")
                                    )
                            ) && is_fully_untyped_arm_expr(&args[0])
                        }
                        ExprKind::MethodCall { method, args, .. }
                            if method == "then_some" && args.len() == 1 =>
                        {
                            is_fully_untyped_arm_expr(&args[0])
                        }
                        _ => false,
                    }
                }
                let mut arm_order: Vec<usize> = (0..arms.len()).collect();
                if res_ty.is_none() {
                    let prio: Vec<u8> = arms
                        .iter()
                        .map(|a| {
                            if is_bare_none_path(&a.body) {
                                5u8
                            } else if is_deferred_err_arm(&a.body) {
                                4u8
                            } else if is_deferred_ok_arm(&a.body)
                                || self.expr_has_unbound_generic_ret(&a.body)
                            {
                                3u8
                            } else if is_fully_untyped_arm_expr(&a.body) {
                                2u8
                            } else if is_untyped_arm_expr(&a.body) {
                                1u8
                            } else {
                                0u8
                            }
                        })
                        .collect();
                    if prio.iter().any(|&p| p > 0) {
                        arm_order.sort_by_key(|&i| prio[i]);
                    }
                }
                let uninit_before = self.uninit_locals.clone();
                let mut uninit_merged: Option<alloc::collections::BTreeSet<LocalId>> = None;
                let mut hir_arms_slots: Vec<Option<HirMatchArm>> = vec![None; arms.len()];
                let mut handled_complementary_enum = false;
                if res_ty.is_none() && arms.len() >= 2 {
                    let mut common_egid: Option<GenericTypeId> = None;
                    let mut arm_specs: Vec<(usize, &Expr, Span)> = Vec::with_capacity(arms.len());
                    let mut all_match = true;
                    for arm in arms {
                        let mut abody = &arm.body;
                        while let ExprKind::Block { block, .. } = &abody.kind {
                            if block.stmts.is_empty()
                                && let Some(t) = block.tail.as_deref()
                            {
                                abody = t;
                            } else {
                                break;
                            }
                        }
                        if let ExprKind::Call {
                            callee,
                            args: cargs,
                        } = &abody.kind
                            && cargs.len() == 1
                            && !self.expr_has_unbound_generic_ret(&cargs[0])
                            && !expr_needs_inference_hint(&cargs[0])
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && let Some((egid, vidx)) = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                            && common_egid.is_none_or(|g| g == egid)
                            && {
                                let tpl = &self.sema.generic_types[egid.0 as usize];
                                tpl.generics.len() == 2
                                    && matches!(
                                        &tpl.kind,
                                        GenericTypeKind::Enum(ed)
                                            if matches!(&ed.variants[vidx].kind, StructKind::Tuple(fs) if fs.len() == 1)
                                    )
                            }
                        {
                            common_egid = Some(egid);
                            arm_specs.push((vidx, &cargs[0], abody.span));
                        } else {
                            all_match = false;
                            break;
                        }
                    }
                    let distinct_variants = arm_specs
                        .iter()
                        .map(|(v, _, _)| *v)
                        .collect::<alloc::collections::BTreeSet<_>>()
                        .len();
                    if all_match
                        && distinct_variants >= 2
                        && let Some(egid) = common_egid
                        && {
                            let tpl = &self.sema.generic_types[egid.0 as usize];
                            if let (
                                GenericParam::Type { name: g0, .. },
                                GenericParam::Type { name: g1, .. },
                                GenericTypeKind::Enum(ed),
                            ) = (&tpl.generics[0], &tpl.generics[1], &tpl.kind)
                            {
                                let covers_g = |gname: &str| {
                                    arm_specs.iter().any(|&(vidx, _, _)| {
                                        matches!(
                                            &ed.variants[vidx].kind,
                                            StructKind::Tuple(fs)
                                                if fs.len() == 1
                                                    && super::ast_util::type_expr_mentions_ident(
                                                        &fs[0].ty, gname,
                                                    )
                                        )
                                    })
                                };
                                covers_g(g0) && covers_g(g1)
                            } else {
                                false
                            }
                        }
                    {
                        let tpl = self.sema.generic_types[egid.0 as usize].clone();
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        let mut checked_parts = Vec::with_capacity(arms.len());
                        for (arm_idx, (vidx, arg_expr, body_span)) in
                            arm_specs.into_iter().enumerate()
                        {
                            let arm = &arms[arm_idx];
                            self.uninit_locals = uninit_before.clone();
                            self.push_scope();
                            let hpat = self.check_pat(&arm.pat, sty)?;
                            let hguard = match &arm.guard {
                                Some(g) => {
                                    let hg = self.check_expr(g, Some(TY_BOOL))?;
                                    if hg.ty != TY_BOOL && hg.ty != TY_NEVER {
                                        self.pop_scope();
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            g.span,
                                            "match guard must have type `bool`",
                                        ));
                                    }
                                    Some(hg)
                                }
                                None => None,
                            };
                            let harg = self.check_expr(arg_expr, None)?;
                            self.pop_scope();
                            let arm_uninit = self.uninit_locals.clone();
                            uninit_merged = Some(match uninit_merged {
                                None => arm_uninit,
                                Some(mut prev) => {
                                    prev.retain(|id| arm_uninit.contains(id));
                                    prev
                                }
                            });
                            if let GenericTypeKind::Enum(ed) = &tpl.kind
                                && let StructKind::Tuple(fs) = &ed.variants[vidx].kind
                                && let Some(ft) = fs.first()
                            {
                                self.sema.unify_type_expr(
                                    &ft.ty,
                                    harg.ty,
                                    &tpl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                            checked_parts.push((arm_idx, hpat, hguard, vidx, harg, body_span));
                        }
                        if let (
                            GenericParam::Type { name: g0, .. },
                            GenericParam::Type { name: g1, .. },
                        ) = (&tpl.generics[0], &tpl.generics[1])
                            && let (Some(&t0), Some(&t1)) =
                                (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                        {
                            let enum_ty = self.sema.instantiate_generic_type_mono(
                                egid,
                                vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                                span,
                            )?;
                            let et = match self.sema.types.get(enum_ty).clone() {
                                TypeKind::Enum(et) => et,
                                _ => unreachable!(),
                            };
                            for (arm_idx, hpat, hguard, vidx, harg, body_span) in checked_parts {
                                let v = &et.variants[vidx];
                                let coerced = self.coerce_expr(harg, v.fields[0].ty)?;
                                hir_arms_slots[arm_idx] = Some(HirMatchArm {
                                    pat: hpat,
                                    guard: hguard,
                                    body: HirExpr {
                                        kind: HirExprKind::EnumInit {
                                            variant_idx: vidx,
                                            discriminant: v.discriminant,
                                            fields: vec![(0, coerced)],
                                        },
                                        ty: enum_ty,
                                        span: body_span,
                                    },
                                    span: arms[arm_idx].span,
                                });
                            }
                            res_ty = Some(enum_ty);
                            handled_complementary_enum = true;
                        }
                    }
                }
                if !handled_complementary_enum && res_ty.is_none() && arms.len() >= 2 {
                    fn is_div_arm(e: &Expr) -> bool {
                        match &e.kind {
                            ExprKind::Return { .. }
                            | ExprKind::Break { value: None, .. }
                            | ExprKind::Continue { .. }
                            | ExprKind::Panic { .. } => true,
                            ExprKind::Block { block, .. } => {
                                if let Some(t) = block.tail.as_deref() {
                                    is_div_arm(t)
                                } else {
                                    block.stmts.last().is_some_and(|st| {
                                        matches!(&st.kind, StmtKind::Expr { expr, .. } if is_div_arm(expr))
                                    })
                                }
                            }
                            _ => false,
                        }
                    }
                    fn peel_arm_body(mut e: &Expr) -> &Expr {
                        while let ExprKind::Block { block, .. } = &e.kind {
                            if block.stmts.is_empty()
                                && let Some(t) = block.tail.as_deref()
                            {
                                e = t;
                            } else {
                                break;
                            }
                        }
                        e
                    }
                    let mut tup_len_opt: Option<usize> = None;
                    let mut all_tup_or_div = true;
                    let mut any_untyped_slot = false;
                    let mut peeled_bodies: Vec<(&Expr, bool)> = Vec::with_capacity(arms.len());
                    for arm in arms {
                        let b = peel_arm_body(&arm.body);
                        if is_div_arm(b) {
                            peeled_bodies.push((b, true));
                        } else if let ExprKind::Tuple(es) = &b.kind
                            && es.len() >= 2
                        {
                            if let Some(prev_len) = tup_len_opt {
                                if prev_len != es.len() {
                                    all_tup_or_div = false;
                                    break;
                                }
                            } else {
                                tup_len_opt = Some(es.len());
                            }
                            if es.iter().any(is_untyped_arm_expr) {
                                any_untyped_slot = true;
                            }
                            peeled_bodies.push((b, false));
                        } else {
                            all_tup_or_div = false;
                            break;
                        }
                    }
                    if all_tup_or_div
                        && any_untyped_slot
                        && let Some(tup_len) = tup_len_opt
                        && (0..tup_len).all(|slot| {
                            peeled_bodies.iter().any(|&(b, is_div)| {
                                !is_div
                                    && matches!(&b.kind, ExprKind::Tuple(es) if !is_untyped_arm_expr(&es[slot]))
                            })
                        })
                    {
                        let mut slot_tys: Vec<Option<TypeId>> = vec![None; tup_len];
                        let mut arm_states = Vec::with_capacity(arms.len());
                        for (arm_idx, &(b, is_div)) in peeled_bodies.iter().enumerate() {
                            let arm = &arms[arm_idx];
                            self.uninit_locals = uninit_before.clone();
                            self.push_scope();
                            let hpat = self.check_pat(&arm.pat, sty)?;
                            let hguard = match &arm.guard {
                                Some(g) => {
                                    let hg = self.check_expr(g, Some(TY_BOOL))?;
                                    if hg.ty != TY_BOOL && hg.ty != TY_NEVER {
                                        self.pop_scope();
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            g.span,
                                            "match guard must have type `bool`",
                                        ));
                                    }
                                    Some(hg)
                                }
                                None => None,
                            };
                            if is_div {
                                let hbody = self.check_expr(&arm.body, None)?;
                                self.pop_scope();
                                arm_states.push((
                                    arm_idx,
                                    hpat,
                                    hguard,
                                    None,
                                    Some(hbody),
                                    b.span,
                                ));
                            } else if let ExprKind::Tuple(es) = &b.kind {
                                let mut slots: Vec<Option<HirExpr>> = vec![None; tup_len];
                                for j in 0..tup_len {
                                    if !is_untyped_arm_expr(&es[j]) {
                                        let he = self.check_expr(&es[j], slot_tys[j])?;
                                        if slot_tys[j].is_none() && he.ty != TY_NEVER {
                                            slot_tys[j] = Some(he.ty);
                                        }
                                        slots[j] = Some(he);
                                    }
                                }
                                let saved_scope = self.scopes.pop().unwrap();
                                let arm_uninit = self.uninit_locals.clone();
                                arm_states.push((
                                    arm_idx,
                                    hpat,
                                    hguard,
                                    Some((saved_scope, arm_uninit, es.as_slice(), slots)),
                                    None,
                                    b.span,
                                ));
                            }
                        }
                        if slot_tys.iter().all(Option::is_some) {
                            let final_slot_tys: Vec<TypeId> =
                                slot_tys.iter().map(|t| t.unwrap()).collect();
                            let tup_ty = self.sema.types.intern_tuple(final_slot_tys.clone());
                            for (arm_idx, hpat, hguard, tup_state, div_body, bspan) in arm_states {
                                if let Some(hbody) = div_body {
                                    let coerced = self.coerce_expr(hbody, tup_ty)?;
                                    hir_arms_slots[arm_idx] = Some(HirMatchArm {
                                        pat: hpat,
                                        guard: hguard,
                                        body: coerced,
                                        span: arms[arm_idx].span,
                                    });
                                } else if let Some((saved_scope, arm_uninit, es, mut slots)) =
                                    tup_state
                                {
                                    self.uninit_locals = arm_uninit;
                                    self.scopes.push(saved_scope);
                                    let mut final_elems = Vec::with_capacity(tup_len);
                                    for j in 0..tup_len {
                                        let he = match slots[j].take() {
                                            Some(existing) => existing,
                                            None => {
                                                self.check_expr(&es[j], Some(final_slot_tys[j]))?
                                            }
                                        };
                                        final_elems.push(self.coerce_expr(he, final_slot_tys[j])?);
                                    }
                                    self.pop_scope();
                                    let post_uninit = self.uninit_locals.clone();
                                    uninit_merged = Some(match uninit_merged {
                                        None => post_uninit,
                                        Some(mut prev) => {
                                            prev.retain(|id| post_uninit.contains(id));
                                            prev
                                        }
                                    });
                                    hir_arms_slots[arm_idx] = Some(HirMatchArm {
                                        pat: hpat,
                                        guard: hguard,
                                        body: HirExpr {
                                            kind: HirExprKind::TupleInit(final_elems),
                                            ty: tup_ty,
                                            span: bspan,
                                        },
                                        span: arms[arm_idx].span,
                                    });
                                }
                            }
                            res_ty = Some(tup_ty);
                            handled_complementary_enum = true;
                        }
                    }
                }
                if !handled_complementary_enum {
                    if let Some(rt) = res_ty
                        && let TypeKind::Tuple(tt) = self.sema.types.get(rt).clone()
                    {
                        let mut downgraded = tt.elems.clone();
                        let mut changed = false;
                        for (slot_i, slot_ty) in downgraded.iter_mut().enumerate() {
                            if let TypeKind::Ref {
                                mutable: true,
                                inner,
                            } = *self.sema.types.get(*slot_ty)
                                && arms.iter().any(|other_arm| {
                                    let mut ob = &other_arm.body;
                                    while let ExprKind::Block { block, .. } = &ob.kind {
                                        if let Some(t) = block.tail.as_deref() {
                                            ob = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    matches!(
                                        &ob.kind,
                                        ExprKind::Tuple(es)
                                            if matches!(
                                                es.get(slot_i).map(|e| &e.kind),
                                                Some(ExprKind::Unary {
                                                    op: UnaryOp::AddrOf,
                                                    ..
                                                })
                                            )
                                    )
                                })
                            {
                                *slot_ty = self.sema.types.intern_ref(false, inner);
                                changed = true;
                            }
                        }
                        if changed {
                            res_ty = Some(self.sema.types.intern_tuple(downgraded));
                        }
                    }
                    let prev_match_prov_err = self.provisional_result_err;
                    let mut set_match_prov_err = false;
                    if self.is_inferring_ret
                        && self.inferred_ret.is_none()
                        && self.provisional_result_err.is_none()
                        && let Some(rt) = res_ty
                        && let TypeKind::Enum(ret_et) = self.sema.types.get(rt)
                        && let Some(ev) = ret_et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        self.provisional_result_err = Some(ev.fields[0].ty);
                        set_match_prov_err = true;
                    }
                    let arm_loop_res = (|| -> Result<(), RustError> {
                        for arm_idx in arm_order {
                            let arm = &arms[arm_idx];
                            self.uninit_locals = uninit_before.clone();
                            self.push_scope();
                            let hpat = self.check_pat(&arm.pat, sty)?;
                            let hguard = match &arm.guard {
                                Some(g) => {
                                    let hg = self.check_expr(g, Some(TY_BOOL))?;
                                    if hg.ty != TY_BOOL && hg.ty != TY_NEVER {
                                        self.pop_scope();
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            g.span,
                                            "match guard must have type `bool`",
                                        ));
                                    }
                                    Some(hg)
                                }
                                None => None,
                            };
                            let saved_uninit_arm = self.uninit_locals.clone();
                            let saved_locals_len = self.locals.len();
                            let mut hbody = match self.check_expr(&arm.body, res_ty) {
                                Ok(h) => h,
                                Err(_)
                                    if expected.is_none()
                                        && let Some(rt) = res_ty
                                        && let TypeKind::Ref { inner, .. } =
                                            *self.sema.types.get(rt)
                                        && let TypeKind::Array { elem, .. } =
                                            *self.sema.types.get(inner) =>
                                {
                                    self.uninit_locals = saved_uninit_arm;
                                    self.locals.truncate(saved_locals_len);
                                    let sl = self.sema.types.intern_slice(elem);
                                    let sl_ref = self.sema.types.intern_ref(false, sl);
                                    self.check_expr(&arm.body, Some(sl_ref))?
                                }
                                Err(e)
                                    if expected.is_none()
                                        && e.message.starts_with("mismatched types")
                                        && let Some(rt) = res_ty
                                        && matches!(
                                            self.sema.types.get(rt),
                                            TypeKind::Ref { .. }
                                        ) =>
                                {
                                    self.uninit_locals = saved_uninit_arm;
                                    self.locals.truncate(saved_locals_len);
                                    match self.check_expr(&arm.body, None) {
                                        Ok(h) => h,
                                        Err(_) => return Err(e),
                                    }
                                }
                                Err(e) => return Err(e),
                            };
                            self.pop_scope();
                            if hbody.ty != TY_NEVER {
                                let arm_uninit = self.uninit_locals.clone();
                                uninit_merged = Some(match uninit_merged.take() {
                                    None => arm_uninit,
                                    Some(mut prev) => {
                                        prev.retain(|id| arm_uninit.contains(id));
                                        prev
                                    }
                                });
                            }
                            if res_ty.is_none() && hbody.ty != TY_NEVER {
                                let mut chosen = hbody.ty;
                                if expected.is_none()
                                    && let Some((_, ref ep_te, None)) =
                                        self.expected_partial_ty.clone()
                                    && let Ok(lifted) =
                                        self.resolve_partial_type_expr(ep_te, chosen)
                                    && lifted != chosen
                                    && let Ok(coerced) = self.coerce_expr(hbody.clone(), lifted)
                                {
                                    hbody = coerced;
                                    chosen = lifted;
                                }
                                if let TypeKind::Tuple(tt) = self.sema.types.get(chosen).clone() {
                                    let mut downgraded = tt.elems.clone();
                                    let mut changed = false;
                                    for (slot_i, slot_ty) in downgraded.iter_mut().enumerate() {
                                        if let TypeKind::Ref {
                                            mutable: true,
                                            inner,
                                        } = *self.sema.types.get(*slot_ty)
                                            && arms.iter().any(|other_arm| {
                                                let mut ob = &other_arm.body;
                                                while let ExprKind::Block { block, .. } = &ob.kind {
                                                    if let Some(t) = block.tail.as_deref() {
                                                        ob = t;
                                                    } else {
                                                        break;
                                                    }
                                                }
                                                matches!(
                                                    &ob.kind,
                                                    ExprKind::Tuple(es)
                                                        if matches!(
                                                            es.get(slot_i).map(|e| &e.kind),
                                                            Some(ExprKind::Unary {
                                                                op: UnaryOp::AddrOf,
                                                                ..
                                                            })
                                                        )
                                                )
                                            })
                                        {
                                            *slot_ty = self.sema.types.intern_ref(false, inner);
                                            changed = true;
                                        }
                                    }
                                    if changed {
                                        let lub_ty = self.sema.types.intern_tuple(downgraded);
                                        if let Ok(coerced) = self.coerce_expr(hbody.clone(), lub_ty)
                                        {
                                            hbody = coerced;
                                            chosen = lub_ty;
                                        }
                                    }
                                }
                                if expected.is_none()
                                    && arms.len() >= 2
                                    && let Some(cinfo) = self.sema.closures.get(&chosen).cloned()
                                    && cinfo.plain_fn.is_some()
                                    && arms
                                        .iter()
                                        .any(|oa| matches!(oa.body.kind, ExprKind::Closure { .. }))
                                {
                                    let fp = self.sema.types.intern_fn_ptr(FnPtrType {
                                        params: cinfo.params,
                                        ret: cinfo.ret,
                                        is_c_abi: false,
                                        is_variadic: false,
                                    });
                                    if let Ok(coerced) = self.coerce_expr(hbody.clone(), fp) {
                                        hbody = coerced;
                                        chosen = fp;
                                    }
                                }
                                res_ty = Some(chosen);
                            }
                            hir_arms_slots[arm_idx] = Some(HirMatchArm {
                                pat: hpat,
                                guard: hguard,
                                body: hbody,
                                span: arm.span,
                            });
                        }
                        Ok(())
                    })();
                    if set_match_prov_err {
                        self.provisional_result_err = prev_match_prov_err;
                    }
                    arm_loop_res?;
                }
                if let Some(merged) = uninit_merged {
                    self.uninit_locals = merged;
                } else {
                    self.uninit_locals = uninit_before;
                }
                hir_arms.extend(hir_arms_slots.into_iter().flatten());

                // Run Maranget exhaustiveness check!
                if let Err(witness) = check_match_exhaustive(&self.sema.types, sty, &hir_arms) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("non-exhaustive patterns: `{witness}` not covered"),
                    ));
                }

                let mut final_ty = res_ty.unwrap_or(TY_NEVER);
                if expected.is_none() {
                    // LUB deref coercion across arms (e.g. `&Arc<str>` + `&str` -> `&str`).
                    let needs_lub = hir_arms.iter().any(|a| {
                        a.body.ty != TY_NEVER
                            && a.body.ty != final_ty
                            && self.coerce_expr(a.body.clone(), final_ty).is_err()
                    });
                    if needs_lub {
                        for cand in hir_arms.iter().map(|a| a.body.ty) {
                            if cand != TY_NEVER
                                && cand != final_ty
                                && hir_arms.iter().all(|a| {
                                    a.body.ty == TY_NEVER
                                        || a.body.ty == cand
                                        || self.coerce_expr(a.body.clone(), cand).is_ok()
                                })
                            {
                                final_ty = cand;
                                break;
                            }
                        }
                    }
                }
                let mut coerced_arms = Vec::with_capacity(hir_arms.len());
                for mut arm in hir_arms {
                    arm.body = self.coerce_expr(arm.body, final_ty)?;
                    coerced_arms.push(arm);
                }
                Ok(HirExpr {
                    kind: HirExprKind::Match {
                        scrutinee: Box::new(hs),
                        arms: coerced_arms,
                        drop_before_else: false,
                    },
                    ty: final_ty,
                    span,
                })
            }
            ExprKind::Loop { label, body } => {
                let lid = self.sema.fresh_label_id();
                let pre_break_ty = expected.or_else(|| {
                    type LoopBreakInfo<'b> = (&'b Expr, Option<TypeId>, Option<(bool, TypeId)>);
                    fn collect_loop_breaks<'b>(
                        this: &mut BodyChecker<'_>,
                        blk: &'b Block,
                        target_label: Option<&str>,
                        inside_inner_loop: bool,
                        out: &mut Vec<LoopBreakInfo<'b>>,
                    ) {
                        let mark = this.hint_env.len();
                        for st in &blk.stmts {
                            match &st.kind {
                                StmtKind::Let {
                                    pat,
                                    ty,
                                    init,
                                    else_blk,
                                    ..
                                } => {
                                    if let Some(e) = init {
                                        collect_expr_breaks(
                                            this,
                                            e,
                                            target_label,
                                            inside_inner_loop,
                                            out,
                                        );
                                    }
                                    if let Some(eb) = else_blk {
                                        collect_loop_breaks(
                                            this,
                                            eb,
                                            target_label,
                                            inside_inner_loop,
                                            out,
                                        );
                                    }
                                    let bty = ty
                                        .as_ref()
                                        .and_then(|te| {
                                            this.sema
                                                .resolve_type(te, this.mod_id, this.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            init.as_ref().and_then(|e| this.quick_infer_expr_ty(e))
                                        });
                                    if let Some(bt) = bty {
                                        this.push_pat_hint_bindings(pat, bt, "");
                                    }
                                }
                                StmtKind::Expr { expr, .. } => {
                                    collect_expr_breaks(
                                        this,
                                        expr,
                                        target_label,
                                        inside_inner_loop,
                                        out,
                                    );
                                }
                                StmtKind::Item(_) => {}
                            }
                        }
                        if let Some(t) = &blk.tail {
                            collect_expr_breaks(this, t, target_label, inside_inner_loop, out);
                        }
                        this.hint_env.truncate(mark);
                    }
                    fn collect_expr_breaks<'b>(
                        this: &mut BodyChecker<'_>,
                        e: &'b Expr,
                        target_label: Option<&str>,
                        inside_inner_loop: bool,
                        out: &mut Vec<LoopBreakInfo<'b>>,
                    ) {
                        match &e.kind {
                            ExprKind::Break {
                                label: bl,
                                value: Some(v),
                            } => {
                                let matches = match bl.as_deref() {
                                    None => !inside_inner_loop,
                                    Some(l) => target_label == Some(l),
                                };
                                if matches {
                                    let inf = this.quick_infer_expr_ty(v);
                                    let ok_err = if let ExprKind::Call { callee, args } = &v.kind
                                        && args.len() == 1
                                        && let ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } = &callee.kind
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                    {
                                        match segs.last().map(String::as_str) {
                                            Some("Ok") => this
                                                .quick_infer_expr_ty(&args[0])
                                                .map(|t| (true, t)),
                                            Some("Err") => this
                                                .quick_infer_expr_ty(&args[0])
                                                .map(|t| (false, t)),
                                            _ => None,
                                        }
                                    } else {
                                        None
                                    };
                                    out.push((v, inf, ok_err));
                                }
                            }
                            ExprKind::Block { block, .. } => {
                                collect_loop_breaks(
                                    this,
                                    block,
                                    target_label,
                                    inside_inner_loop,
                                    out,
                                );
                            }
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                            } => {
                                collect_expr_breaks(
                                    this,
                                    cond,
                                    target_label,
                                    inside_inner_loop,
                                    out,
                                );
                                collect_loop_breaks(
                                    this,
                                    then_blk,
                                    target_label,
                                    inside_inner_loop,
                                    out,
                                );
                                if let Some(ee) = else_expr {
                                    collect_expr_breaks(
                                        this,
                                        ee,
                                        target_label,
                                        inside_inner_loop,
                                        out,
                                    );
                                }
                            }
                            ExprKind::IfLet {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } => {
                                collect_expr_breaks(
                                    this,
                                    scrutinee,
                                    target_label,
                                    inside_inner_loop,
                                    out,
                                );
                                let mark = this.hint_env.len();
                                if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                                    this.push_pat_hint_bindings(pat, sty, "");
                                }
                                collect_loop_breaks(
                                    this,
                                    then_blk,
                                    target_label,
                                    inside_inner_loop,
                                    out,
                                );
                                this.hint_env.truncate(mark);
                                if let Some(ee) = else_expr {
                                    collect_expr_breaks(
                                        this,
                                        ee,
                                        target_label,
                                        inside_inner_loop,
                                        out,
                                    );
                                }
                            }
                            ExprKind::Match { scrutinee, arms } => {
                                collect_expr_breaks(
                                    this,
                                    scrutinee,
                                    target_label,
                                    inside_inner_loop,
                                    out,
                                );
                                let sty = this.quick_infer_expr_ty(scrutinee);
                                for arm in arms {
                                    let mark = this.hint_env.len();
                                    this.push_pat_shadow_none(&arm.pat, "");
                                    if let Some(st) = sty {
                                        this.push_pat_hint_bindings(&arm.pat, st, "");
                                    } else {
                                        fn push_concrete_enum_pat_hints(
                                            this: &mut BodyChecker<'_>,
                                            p: &Pat,
                                        ) {
                                            match &p.kind {
                                                PatKind::TupleStruct { path, elems, .. }
                                                    if path.len() >= 2 =>
                                                {
                                                    if let Some((ety, vidx)) =
                                                        this.sema.resolve_enum_variant_path(
                                                            path,
                                                            this.mod_id,
                                                            this.self_ty,
                                                        )
                                                        && let TypeKind::Enum(et) =
                                                            this.sema.types.get(ety).clone()
                                                        && let Some(v) = et.variants.get(vidx)
                                                    {
                                                        for (ep, f) in
                                                            elems.iter().zip(v.fields.iter())
                                                        {
                                                            this.push_pat_hint_bindings(
                                                                ep, f.ty, "",
                                                            );
                                                        }
                                                    } else {
                                                        for ep in elems {
                                                            push_concrete_enum_pat_hints(this, ep);
                                                        }
                                                    }
                                                }
                                                PatKind::Or(ps) => {
                                                    for sp in ps {
                                                        push_concrete_enum_pat_hints(this, sp);
                                                    }
                                                }
                                                _ => {}
                                            }
                                        }
                                        push_concrete_enum_pat_hints(this, &arm.pat);
                                    }
                                    collect_expr_breaks(
                                        this,
                                        &arm.body,
                                        target_label,
                                        inside_inner_loop,
                                        out,
                                    );
                                    this.hint_env.truncate(mark);
                                }
                            }
                            ExprKind::Loop { body: lb, .. }
                            | ExprKind::While { body: lb, .. }
                            | ExprKind::WhileLet { body: lb, .. }
                            | ExprKind::For { body: lb, .. }
                                if target_label.is_some() =>
                            {
                                collect_loop_breaks(this, lb, target_label, true, out);
                            }
                            _ => {}
                        }
                    }
                    let mut bvals = Vec::new();
                    collect_loop_breaks(self, body, label.as_deref(), false, &mut bvals);
                    if bvals.len() <= 1 {
                        return None;
                    }
                    let ok_break = bvals
                        .iter()
                        .find_map(|(_, _, oe)| oe.and_then(|(is_ok, t)| is_ok.then_some(t)));
                    let err_break = bvals
                        .iter()
                        .find_map(|(_, _, oe)| oe.and_then(|(is_ok, t)| (!is_ok).then_some(t)));
                    if let (Some(ok_t), Some(err_t)) = (ok_break, err_break)
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ok_t), MonoArg::Type(err_t)],
                            span,
                        )
                    {
                        return Some(rt);
                    }
                    let is_unbound: Vec<bool> = bvals
                        .iter()
                        .map(|(e, _, _)| self.expr_has_unbound_generic_ret(e))
                        .collect();
                    let has_concrete = is_unbound.iter().any(|&u| !u);
                    let raw_exprs: Vec<&Expr> = bvals
                        .iter()
                        .zip(is_unbound.iter())
                        .filter(|&(_, &u)| !has_concrete || !u)
                        .map(|((e, _, _), _)| *e)
                        .collect();
                    self.infer_common_array_elem_ty(&raw_exprs, span, false)
                        .or_else(|| {
                            bvals
                                .iter()
                                .zip(is_unbound.iter())
                                .find_map(|((_, t, _), &u)| {
                                    (!has_concrete || !u)
                                        .then(|| t.filter(|&ty| !self.sema.types.is_unsized(ty)))
                                        .flatten()
                                })
                        })
                });
                self.loops.push(LoopCtx {
                    label: label.clone(),
                    label_id: lid,
                    is_block: false,
                    break_ty: pre_break_ty,
                });
                let hb = self.check_block(body, Some(TY_UNIT))?;
                let ctx = self.loops.pop().unwrap();
                let ty = ctx.break_ty.unwrap_or(TY_NEVER);
                Ok(HirExpr {
                    kind: HirExprKind::Loop {
                        label_id: lid,
                        body: hb,
                    },
                    ty,
                    span,
                })
            }
            ExprKind::While { label, cond, body } => {
                let lid = self.sema.fresh_label_id();
                self.loops.push(LoopCtx {
                    label: label.clone(),
                    label_id: lid,
                    is_block: false,
                    break_ty: Some(TY_UNIT),
                });
                self.push_scope();
                let hc_res = self.check_expr(cond, Some(TY_BOOL));
                let hc = match hc_res {
                    Ok(c) => c,
                    Err(e) => {
                        self.pop_scope();
                        self.loops.pop();
                        return Err(e);
                    }
                };
                let hb_res = self.check_block(body, Some(TY_UNIT));
                self.pop_scope();
                self.loops.pop();
                let hb = hb_res?;
                // Lower `while cond { body }` into `loop { if !cond { break; } body }`.
                let break_if_false = HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Not,
                                    expr: Box::new(hc),
                                },
                                ty: TY_BOOL,
                                span: cond.span,
                            }),
                            then_blk: HirBlock {
                                stmts: vec![HirStmt::Expr {
                                    expr: HirExpr {
                                        kind: HirExprKind::Break {
                                            label_id: lid,
                                            value: None,
                                        },
                                        ty: TY_NEVER,
                                        span: cond.span,
                                    },
                                    span: cond.span,
                                }],
                                tail: None,
                                ty: TY_NEVER,
                                span: cond.span,
                            },
                            else_expr: None,
                        },
                        ty: TY_UNIT,
                        span: cond.span,
                    },
                    span: cond.span,
                };
                let mut stmts = vec![break_if_false];
                stmts.extend(hb.stmts);
                if let Some(t) = hb.tail {
                    stmts.push(HirStmt::Expr {
                        span: t.span,
                        expr: *t,
                    });
                }
                Ok(HirExpr {
                    kind: HirExprKind::Loop {
                        label_id: lid,
                        body: HirBlock {
                            stmts,
                            tail: None,
                            ty: TY_UNIT,
                            span: body.span,
                        },
                    },
                    ty: TY_UNIT,
                    span,
                })
            }
            ExprKind::WhileLet {
                label,
                pat,
                scrutinee,
                body,
            } => {
                let lid = self.sema.fresh_label_id();
                self.loops.push(LoopCtx {
                    label: label.clone(),
                    label_id: lid,
                    is_block: false,
                    break_ty: Some(TY_UNIT),
                });
                let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, body, None);
                let hs = self.check_expr(scrutinee, scrut_exp)?;
                let mut hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
                if matches!(pat.kind, PatKind::Slice { .. })
                    && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(hs.ty)
                    && !matches!(
                        self.sema.types.get(inner),
                        TypeKind::Slice(_) | TypeKind::Array { .. }
                    )
                {
                    let slice_elem = self.sema.vec_elem_ty(inner).or_else(|| {
                        let dtid = self.sema.core_trait_id("ops", "Deref")?;
                        let tgt = self.sema.resolve_assoc_type(inner, Some(dtid), "Target")?;
                        match self.sema.types.get(tgt) {
                            TypeKind::Slice(e) => Some(*e),
                            _ => None,
                        }
                    });
                    if let Some(elem) = slice_elem {
                        let sl = self.sema.types.intern_slice(elem);
                        let sl_ref = self.sema.types.intern_ref(mutable, sl);
                        if let Ok(coerced) = self.coerce_expr(hs.clone(), sl_ref) {
                            hs = coerced;
                        }
                    }
                }
                let sty = hs.ty;
                self.push_scope();
                let hpat = self.check_pat(pat, sty)?;
                let hb = self.check_block_inner(body, Some(TY_UNIT))?;
                self.pop_scope();
                self.loops.pop();
                let match_stmt = HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::Match {
                            scrutinee: Box::new(hs),
                            arms: vec![
                                HirMatchArm {
                                    pat: hpat,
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
                                        ty: sty,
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
                            drop_before_else: true,
                        },
                        ty: TY_UNIT,
                        span,
                    },
                    span,
                };
                Ok(HirExpr {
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
                })
            }
            ExprKind::For {
                label,
                pat,
                iter,
                body,
            } => self.check_for_loop(label.clone(), pat, iter, body, span),
            ExprKind::Break { label, value } => {
                let idx = self.find_loop_target(label.as_deref(), true, span)?;
                let label_id = self.loops[idx].label_id;
                let exp = self.loops[idx].break_ty;
                let hv = match value {
                    Some(v) => {
                        let e = self.check_expr(v, exp)?;
                        if self.loops[idx].break_ty.is_none() && e.ty != TY_NEVER {
                            self.loops[idx].break_ty = Some(e.ty);
                        }
                        let target_t = self.loops[idx].break_ty.unwrap_or(e.ty);
                        Some(Box::new(self.coerce_expr(e, target_t)?))
                    }
                    None => {
                        if self.loops[idx].break_ty.is_none() {
                            self.loops[idx].break_ty = Some(TY_UNIT);
                        }
                        None
                    }
                };
                Ok(HirExpr {
                    kind: HirExprKind::Break {
                        label_id,
                        value: hv,
                    },
                    ty: TY_NEVER,
                    span,
                })
            }
            ExprKind::Continue { label } => {
                let idx = self.find_loop_target(label.as_deref(), false, span)?;
                let label_id = self.loops[idx].label_id;
                Ok(HirExpr {
                    kind: HirExprKind::Continue { label_id },
                    ty: TY_NEVER,
                    span,
                })
            }
            ExprKind::Return { value } => {
                if self
                    .outer_fn_ret_ty
                    .map(|(inf, _)| inf)
                    .unwrap_or(self.is_inferring_ret)
                {
                    let prev_hint = self.expected_closure_sig.clone();
                    if let Some(ref rpit) = self.rpit_sig {
                        self.expected_closure_sig = Some((rpit.params.clone(), Some(rpit.ret)));
                    }
                    let hv = match value {
                        Some(v) => {
                            if let Some(fut_out) = self.rpit_future_output
                                && let ExprKind::Async {
                                    is_move,
                                    ret,
                                    body,
                                    capture_all_locals,
                                } = &v.kind
                            {
                                let e = self.check_async_expr_with_out(
                                    *is_move,
                                    ret.as_deref(),
                                    body,
                                    *capture_all_locals,
                                    None,
                                    Some(fut_out),
                                    v.span,
                                )?;
                                if e.ty != TY_NEVER {
                                    self.inferred_ret.get_or_insert(e.ty);
                                }
                                Some(Box::new(e))
                            } else if self.inferred_ret.is_none() && is_bare_none_path(v) {
                                let prov = self
                                    .provisional_try_ret
                                    .filter(|&pt| {
                                        matches!(
                                            self.sema.types.get(pt),
                                            TypeKind::Enum(et)
                                                if et.variants.iter().any(|var| {
                                                    var.name == "None" && var.fields.is_empty()
                                                })
                                        )
                                    })
                                    .or_else(|| {
                                        let ogid = self.sema.core_option_gid()?;
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                ogid,
                                                vec![MonoArg::Type(TY_UNIT)],
                                                v.span,
                                            )
                                            .ok()
                                    });
                                if let Some(pt) = prov {
                                    self.provisional_try_ret.get_or_insert(pt);
                                    let e = self.check_expr(v, Some(pt))?;
                                    Some(Box::new(e))
                                } else {
                                    let e = self.check_expr(v, None)?;
                                    if e.ty != TY_NEVER {
                                        self.inferred_ret = Some(e.ty);
                                    }
                                    Some(Box::new(e))
                                }
                            } else if self.inferred_ret.is_none()
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &v.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("Pending")
                                && let Some(pgid) = self.sema.core_poll_gid()
                                && self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    .is_some_and(|(g, _)| g == pgid)
                            {
                                self.rpit_needs_recheck = true;
                                None
                            } else if self.inferred_ret.is_none()
                                && let ExprKind::Call { callee, args } = &v.kind
                                && args.len() == 1
                                && (is_bare_none_path(&args[0])
                                    || expr_needs_inference_hint(&args[0])
                                    || self.expr_has_unbound_generic_ret(&args[0]))
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && matches!(segs.last().map(String::as_str), Some("Ok" | "Ready"))
                            {
                                if let Some(gfid) =
                                    self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                {
                                    let gf = self.sema.generic_fns[gfid.0 as usize].clone();
                                    if let Some(ref ret_te) = gf.decl.ret {
                                        let (umod, exp_te) = self
                                            .expand_type_alias_for_unify(gf.mod_id, ret_te.clone());
                                        if let TypeExprKind::Path {
                                            segs: rsegs,
                                            args: rargs,
                                        } = &exp_te.kind
                                            && rsegs.last().map(String::as_str) == Some("Result")
                                            && let Some(GenericArg::Type(err_te)) = rargs.get(1)
                                            && !type_expr_has_infer(err_te)
                                            && let Ok(err_ty) =
                                                self.sema.resolve_type(err_te, umod, None)
                                        {
                                            if self.provisional_result_err != Some(err_ty) {
                                                self.provisional_try_ret = None;
                                            }
                                            self.provisional_result_err = Some(err_ty);
                                        }
                                    }
                                }
                                if segs.last().map(String::as_str) == Some("Ok")
                                    && self.provisional_result_err.is_some()
                                    && let Ok(e) = self.check_expr(v, None)
                                {
                                    if e.ty != TY_NEVER {
                                        self.inferred_ret = Some(e.ty);
                                    }
                                    Some(Box::new(e))
                                } else {
                                    let arg0_is_vec = match &args[0].kind {
                                        ExprKind::Call {
                                            callee: ac,
                                            args: aargs,
                                        } if aargs.is_empty() => matches!(
                                            &ac.kind,
                                            ExprKind::Path { segs: asegs, .. }
                                                if asegs.len() >= 2
                                                    && asegs[asegs.len() - 2] == "Vec"
                                                    && asegs.last().map(String::as_str) == Some("new")
                                        ),
                                        ExprKind::MethodCall {
                                            method: am,
                                            args: aargs,
                                            ..
                                        } => am == "into_vec" && aargs.is_empty(),
                                        _ => false,
                                    };
                                    if arg0_is_vec && self.partial_rpit_ret.is_none() {
                                        let pm = self.sema.prelude_mod_id.unwrap_or(self.mod_id);
                                        let vec_infer_te = TypeExpr {
                                            kind: TypeExprKind::Path {
                                                segs: vec!["Vec".to_string()],
                                                args: vec![GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Infer,
                                                    span: v.span,
                                                })],
                                            },
                                            span: v.span,
                                        };
                                        let res_te = TypeExpr {
                                            kind: TypeExprKind::Path {
                                                segs: vec!["Result".to_string()],
                                                args: vec![
                                                    GenericArg::Type(vec_infer_te),
                                                    GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Infer,
                                                        span: v.span,
                                                    }),
                                                ],
                                            },
                                            span: v.span,
                                        };
                                        self.partial_rpit_ret = Some((pm, res_te, None));
                                    }
                                    self.rpit_needs_recheck = true;
                                    None
                                }
                            } else if self.inferred_ret.is_none()
                                && (self.provisional_try_ret.is_none()
                                    || self.provisional_result_ok.is_some())
                                && let ExprKind::Call { callee, args } = &v.kind
                                && args.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("Ok")
                                && let Ok(hok) = self.check_expr(&args[0], None)
                                && let Some(rgid) = self.sema.core_result_gid()
                                && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![
                                        MonoArg::Type(hok.ty),
                                        MonoArg::Type(
                                            self.provisional_result_err.unwrap_or(TY_UNIT),
                                        ),
                                    ],
                                    v.span,
                                )
                            {
                                self.provisional_result_ok.get_or_insert(hok.ty);
                                let use_pt = if self.provisional_result_err.is_some() {
                                    self.inferred_ret = Some(pt);
                                    pt
                                } else {
                                    *self.provisional_try_ret.get_or_insert(pt)
                                };
                                let e = self.check_expr(v, Some(use_pt))?;
                                Some(Box::new(e))
                            } else if self.inferred_ret.is_none()
                                && self.provisional_result_ok.is_none()
                                && let ExprKind::Call { callee, args } = &v.kind
                                && args.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("Err")
                                && let Some(rgid) = self.sema.core_result_gid()
                                && let (ok_from_pr, err_from_pr) = {
                                    if let Some((pr_mod, pr_te, pr_subst)) =
                                        self.partial_rpit_ret.clone()
                                    {
                                        let (umod, exp_pr) =
                                            self.expand_type_alias_for_unify(pr_mod, pr_te);
                                        if let TypeExprKind::Path {
                                            segs: pr_segs,
                                            args: pr_args,
                                        } = &exp_pr.kind
                                            && pr_segs.last().map(String::as_str) == Some("Result")
                                        {
                                            let pushed = if let Some(sub) = pr_subst {
                                                self.sema.push_subst(sub);
                                                true
                                            } else {
                                                false
                                            };
                                            let ok_r = match pr_args.first() {
                                                Some(GenericArg::Type(ok_te))
                                                    if !type_expr_has_infer(ok_te)
                                                        && !matches!(
                                                            ok_te.kind,
                                                            TypeExprKind::ImplTrait { .. }
                                                                | TypeExprKind::ImplFn(_)
                                                        ) =>
                                                {
                                                    self.sema
                                                        .resolve_type(ok_te, umod, self.self_ty)
                                                        .ok()
                                                }
                                                _ => None,
                                            };
                                            let err_r = match pr_args.get(1) {
                                                Some(GenericArg::Type(err_te))
                                                    if !type_expr_has_infer(err_te)
                                                        && !matches!(
                                                            err_te.kind,
                                                            TypeExprKind::ImplTrait { .. }
                                                                | TypeExprKind::ImplFn(_)
                                                        ) =>
                                                {
                                                    self.sema
                                                        .resolve_type(err_te, umod, self.self_ty)
                                                        .ok()
                                                }
                                                _ => None,
                                            };
                                            if pushed {
                                                self.sema.pop_subst();
                                            }
                                            (ok_r, err_r)
                                        } else {
                                            (None, None)
                                        }
                                    } else {
                                        (None, None)
                                    }
                                }
                                && let Ok(herr) = self.check_expr(&args[0], err_from_pr)
                            {
                                if let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![
                                        MonoArg::Type(ok_from_pr.unwrap_or(TY_UNIT)),
                                        MonoArg::Type(herr.ty),
                                    ],
                                    v.span,
                                ) {
                                    if ok_from_pr.is_some() {
                                        self.inferred_ret = Some(pt);
                                    } else {
                                        self.provisional_try_ret.get_or_insert(pt);
                                        self.rpit_needs_recheck = true;
                                    }
                                    let e = self.check_expr(v, Some(pt))?;
                                    Some(Box::new(e))
                                } else {
                                    let e = self.check_expr(v, None)?;
                                    if e.ty != TY_NEVER {
                                        self.inferred_ret = Some(e.ty);
                                    }
                                    Some(Box::new(e))
                                }
                            } else if self.inferred_ret.is_none()
                                && self.provisional_result_ok.is_none()
                                && let ExprKind::Call { callee, args } = &v.kind
                                && args.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("Err")
                                && self.expr_has_unbound_generic_ret(&args[0])
                            {
                                self.rpit_needs_recheck = true;
                                None
                            } else if self.inferred_ret.is_none()
                                && self.provisional_result_ok.is_none()
                                && {
                                    let mut base = v.as_ref();
                                    let mut peeled_err_method = false;
                                    while let ExprKind::MethodCall {
                                        receiver, method, ..
                                    } = &base.kind
                                        && matches!(
                                            method.as_str(),
                                            "context"
                                                | "with_context"
                                                | "map_err"
                                                | "or_raise"
                                                | "or_error"
                                        )
                                    {
                                        peeled_err_method = true;
                                        base = receiver;
                                    }
                                    peeled_err_method
                                        && matches!(
                                            &base.kind,
                                            ExprKind::Call { callee, args }
                                                if args.len() == 1
                                                    && matches!(
                                                        &callee.kind,
                                                        ExprKind::Path {
                                                            segs,
                                                            parent_ty_args,
                                                            ty_args,
                                                        } if parent_ty_args.is_empty()
                                                            && ty_args.is_empty()
                                                            && segs.last().map(String::as_str)
                                                                == Some("Err")
                                                    )
                                        )
                                }
                            {
                                let prev_try_ok = self.try_ok_hint.take();
                                let e_res = self.check_expr(v, None);
                                self.try_ok_hint = prev_try_ok;
                                self.rpit_needs_recheck = true;
                                if let Ok(pe) = e_res {
                                    if pe.ty != TY_NEVER {
                                        self.provisional_try_ret.get_or_insert(pe.ty);
                                    }
                                    Some(Box::new(pe))
                                } else {
                                    None
                                }
                            } else if self.inferred_ret.is_none()
                                && let ExprKind::Call { callee, args } = &v.kind
                                && args.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && let Some((egid, vidx)) = self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                                && vidx < 2
                                && self.sema.generic_types[egid.0 as usize].generics.len() == 2
                                && Some(egid) != self.sema.core_result_gid()
                                && self
                                    .provisional_either_arm
                                    .is_none_or(|(pe, pv, _)| pe == egid && pv == vidx)
                                && let Ok(harg) = self.check_expr(
                                    &args[0],
                                    self.provisional_either_arm.and_then(|(pe, pv, pt)| {
                                        (pe == egid && pv == vidx).then_some(pt)
                                    }),
                                )
                            {
                                self.provisional_either_arm
                                    .get_or_insert((egid, vidx, harg.ty));
                                Some(Box::new(HirExpr {
                                    kind: HirExprKind::EnumInit {
                                        variant_idx: vidx,
                                        discriminant: vidx as i128,
                                        fields: vec![(0, harg)],
                                    },
                                    ty: TY_UNIT,
                                    span: v.span,
                                }))
                            } else if self.inferred_ret.is_none()
                                && let ExprKind::MethodCall {
                                    receiver: into_recv,
                                    method: into_m,
                                    ty_args: into_ta,
                                    args: into_args,
                                } = &v.kind
                                && into_m == "into"
                                && into_ta.is_empty()
                                && into_args.is_empty()
                                && self.partial_rpit_ret.as_ref().is_some_and(|(_, te, _)| {
                                    matches!(
                                        &te.kind,
                                        TypeExprKind::Path { segs, args }
                                            if args.len() == 1
                                                && segs.last().map(String::as_str) == Some("Poll")
                                    )
                                })
                                && let Some(pgid) = self.sema.core_poll_gid()
                            {
                                let hrecv = self.check_expr(into_recv, None)?;
                                let poll_ty = self.sema.instantiate_generic_type_mono(
                                    pgid,
                                    vec![MonoArg::Type(hrecv.ty)],
                                    v.span,
                                )?;
                                self.inferred_ret = Some(poll_ty);
                                let e = self.check_expr(v, Some(poll_ty))?;
                                Some(Box::new(e))
                            } else if self.inferred_ret.is_none()
                                && self.provisional_result_ok.is_none()
                                && let ExprKind::Call {
                                    callee: r_callee,
                                    args: r_args,
                                } = &v.kind
                                && r_args.len() == 1
                                && matches!(
                                    &r_callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && segs.last().map(String::as_str) == Some("Ready")
                                )
                                && let ExprKind::Call { callee, args } = &r_args[0].kind
                                && args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && segs.last().map(String::as_str) == Some("Err")
                                )
                                && let Ok(herr) = self.check_expr(&args[0], None)
                                && let Some(rgid) = self.sema.core_result_gid()
                                && let Some(pgid) = self.sema.core_poll_gid()
                                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(TY_UNIT), MonoArg::Type(herr.ty)],
                                    v.span,
                                )
                                && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                    pgid,
                                    vec![MonoArg::Type(res_ty)],
                                    v.span,
                                )
                            {
                                self.provisional_try_ret.get_or_insert(pt);
                                let e = self.check_expr(v, Some(pt))?;
                                Some(Box::new(e))
                            } else if self.inferred_ret.is_none()
                                && self.provisional_try_ret.is_none()
                                && self.provisional_either_arm.is_none()
                                && let ExprKind::Call { callee, args } = &v.kind
                                && args.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && !matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                                && self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .is_none()
                                && let Some((egid, v_idx)) = self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                                && self.sema.generic_types[egid.0 as usize].generics.len() == 2
                                && v_idx < 2
                                && let Ok(harg) = self.check_expr(&args[0], None)
                                && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                    egid,
                                    if v_idx == 0 {
                                        vec![MonoArg::Type(harg.ty), MonoArg::Type(TY_UNIT)]
                                    } else {
                                        vec![MonoArg::Type(TY_UNIT), MonoArg::Type(harg.ty)]
                                    },
                                    v.span,
                                )
                            {
                                self.provisional_try_ret.get_or_insert(pt);
                                let e = self.check_expr(v, Some(pt))?;
                                Some(Box::new(e))
                            } else {
                                let exp = self
                                    .inferred_ret
                                    .or_else(|| {
                                        expr_needs_inference_hint(v)
                                            .then(|| {
                                                self.loops
                                                    .last()
                                                    .and_then(|l| l.break_ty)
                                                    .filter(|&t| t != TY_UNIT)
                                            })
                                            .flatten()
                                    })
                                    .or_else(|| {
                                        let item_ty = self.rpit_iter_item?;
                                        let ExprKind::Call { callee, args } = &v.kind else {
                                            return None;
                                        };
                                        if !args.is_empty() {
                                            return None;
                                        }
                                        let ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } = &callee.kind
                                        else {
                                            return None;
                                        };
                                        if !parent_ty_args.is_empty()
                                            || !ty_args.is_empty()
                                            || segs.len() < 2
                                            || !matches!(
                                                segs.last().map(String::as_str),
                                                Some("new" | "default")
                                            )
                                        {
                                            return None;
                                        }
                                        let gid = self.sema.resolve_generic_type_path(
                                            &segs[..segs.len() - 1],
                                            self.mod_id,
                                        )?;
                                        let ugid = self.sema.unwrap_generic_type_alias(gid);
                                        let gens =
                                            &self.sema.generic_types[ugid.0 as usize].generics;
                                        let first_is_ty =
                                            matches!(gens.first(), Some(GenericParam::Type { .. }));
                                        let rest_defaulted = gens.get(1..).is_some_and(|rest| {
                                            rest.iter().all(|gp| {
                                                matches!(
                                                    gp,
                                                    GenericParam::Type {
                                                        default: Some(_),
                                                        ..
                                                    } | GenericParam::Const {
                                                        default: Some(_),
                                                        ..
                                                    }
                                                )
                                            })
                                        });
                                        if !first_is_ty || !rest_defaulted {
                                            return None;
                                        }
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                ugid,
                                                vec![MonoArg::Type(item_ty)],
                                                v.span,
                                            )
                                            .ok()
                                    });
                                let e = match self.check_expr(v, exp) {
                                    Ok(e) => e,
                                    Err(err)
                                        if exp.is_none()
                                            && self.inferred_ret.is_none()
                                            && let Some((_, nom_e)) = self.nom_parser_ie
                                            && let Some(rgid) = self.sema.core_result_gid()
                                            && let Ok(pt) =
                                                self.sema.instantiate_generic_type_mono(
                                                    rgid,
                                                    vec![
                                                        MonoArg::Type(TY_UNIT),
                                                        MonoArg::Type(nom_e),
                                                    ],
                                                    v.span,
                                                ) =>
                                    {
                                        match self.check_expr(v, Some(pt)) {
                                            Ok(pe) => {
                                                self.provisional_try_ret.get_or_insert(pt);
                                                self.rpit_needs_recheck = true;
                                                return Ok(HirExpr {
                                                    kind: HirExprKind::Return {
                                                        value: Some(Box::new(pe)),
                                                    },
                                                    ty: TY_NEVER,
                                                    span,
                                                });
                                            }
                                            Err(_) => return Err(err),
                                        }
                                    }
                                    Err(_)
                                        if exp.is_none()
                                            && self.inferred_ret.is_none()
                                            && (self.rpit_needs_recheck
                                                || self.is_inferring_ret) =>
                                    {
                                        self.rpit_needs_recheck = true;
                                        return Ok(HirExpr {
                                            kind: HirExprKind::Return { value: None },
                                            ty: TY_NEVER,
                                            span,
                                        });
                                    }
                                    Err(err) => return Err(err),
                                };
                                let target = match self.inferred_ret {
                                    Some(t) => t,
                                    None => {
                                        if e.ty != TY_NEVER {
                                            self.inferred_ret = Some(e.ty);
                                        }
                                        e.ty
                                    }
                                };
                                Some(Box::new(self.coerce_expr(e, target)?))
                            }
                        }
                        None => {
                            if self.inferred_ret.is_none() {
                                self.inferred_ret = Some(TY_UNIT);
                            }
                            None
                        }
                    };
                    self.expected_closure_sig = prev_hint;
                    return Ok(HirExpr {
                        kind: HirExprKind::Return { value: hv },
                        ty: TY_NEVER,
                        span,
                    });
                }
                let ret_ty = self.outer_fn_ret_ty.map(|(_, t)| t).unwrap_or(self.ret_ty);
                let hv = match value {
                    Some(v) => {
                        let e = self.check_expr(v, Some(ret_ty))?;
                        Some(Box::new(self.coerce_expr(e, ret_ty)?))
                    }
                    None => {
                        if ret_ty != TY_UNIT {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "`return` with no value in function returning `{}`",
                                    self.sema.types.type_name(ret_ty)
                                ),
                            ));
                        }
                        None
                    }
                };
                Ok(HirExpr {
                    kind: HirExprKind::Return { value: hv },
                    ty: TY_NEVER,
                    span,
                })
            }
            ExprKind::Unary { op, expr: inner } => match op {
                UnaryOp::Neg => {
                    let mut hi = self.check_expr(inner, expected)?;
                    if let TypeKind::Ref { inner: rt, .. } = self.sema.types.get(hi.ty).clone()
                        && self.sema.types.is_numeric(rt)
                    {
                        hi = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(hi),
                            },
                            ty: rt,
                            span,
                        };
                    }
                    if !self.sema.types.is_numeric(hi.ty) {
                        if let Some(call) =
                            self.try_dispatch_unary_op_trait(hi.clone(), "Neg", "neg", span)?
                        {
                            return Ok(call);
                        }
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!("cannot negate type `{}`", self.sema.types.type_name(hi.ty)),
                        ));
                    }
                    let ty = hi.ty;
                    Ok(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Neg,
                            expr: Box::new(hi),
                        },
                        ty,
                        span,
                    })
                }
                UnaryOp::Not => {
                    let mut hi = self.check_expr(inner, expected)?;
                    if let TypeKind::Ref { inner: rt, .. } = self.sema.types.get(hi.ty).clone()
                        && (rt == TY_BOOL || self.sema.types.is_int(rt))
                    {
                        hi = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(hi),
                            },
                            ty: rt,
                            span,
                        };
                    }
                    if hi.ty != TY_BOOL && !self.sema.types.is_int(hi.ty) {
                        if let Some(call) =
                            self.try_dispatch_unary_op_trait(hi.clone(), "Not", "not", span)?
                        {
                            return Ok(call);
                        }
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot apply `!` to type `{}`",
                                self.sema.types.type_name(hi.ty)
                            ),
                        ));
                    }
                    let ty = hi.ty;
                    Ok(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Not,
                            expr: Box::new(hi),
                        },
                        ty,
                        span,
                    })
                }
                UnaryOp::Deref => {
                    let inner_exp = if let ExprKind::MethodCall {
                        method, ty_args, ..
                    } = &inner.kind
                        && matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                        && ty_args.is_empty()
                    {
                        expected.map(|et| self.sema.types.intern_ptr(method == "as_mut_ptr", et))
                    } else if expr_needs_raw_ptr_hint(inner) {
                        expected.map(|et| self.sema.types.intern_ptr(false, et))
                    } else if matches!(
                        &inner.kind,
                        ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                    ) {
                        expected.map(|et| self.sema.types.intern_ptr(false, et))
                    } else if let Some(et) = expected
                        && let ExprKind::MethodCall {
                            receiver: ur,
                            method: um,
                            ..
                        } = &inner.kind
                        && matches!(um.as_str(), "unwrap" | "expect")
                        && matches!(
                            &ur.kind,
                            ExprKind::MethodCall { method: dm, ty_args: dta, .. }
                                if dm == "downcast" && dta.is_empty()
                        )
                        && let Some(bgid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("boxed"),
                                String::from("Box"),
                            ],
                            self.mod_id,
                        )
                    {
                        self.sema
                            .instantiate_generic_type_mono(bgid, vec![MonoArg::Type(et)], span)
                            .ok()
                    } else if let Some(et) = expected
                        && !self.sema.types.is_unsized(et)
                        && let ExprKind::MethodCall {
                            receiver: ur,
                            method: um,
                            ..
                        } = &inner.kind
                        && matches!(um.as_str(), "unwrap" | "expect")
                        && let ExprKind::MethodCall {
                            method: am,
                            ty_args: ata,
                            ..
                        } = &ur.kind
                        && matches!(
                            am.as_str(),
                            "as_array"
                                | "as_array_mut"
                                | "as_mut_array"
                                | "first_chunk"
                                | "last_chunk"
                                | "first_chunk_mut"
                                | "last_chunk_mut"
                        )
                        && ata.is_empty()
                    {
                        let is_mut = matches!(
                            am.as_str(),
                            "as_array_mut" | "as_mut_array" | "first_chunk_mut" | "last_chunk_mut"
                        );
                        Some(self.sema.types.intern_ref(is_mut, et))
                    } else if let Some(et) = expected
                        && !self.sema.types.is_unsized(et)
                        && matches!(inner.kind, ExprKind::Try(_))
                    {
                        Some(self.sema.types.intern_ref(false, et))
                    } else if let Some(et) = expected
                        && let ExprKind::Call { callee, .. } = &inner.kind
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.len() >= 2
                        && self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                            .is_some()
                    {
                        Some(self.sema.types.intern_ref(false, et))
                    } else if let Some(et) = expected
                        && !self.sema.types.is_unsized(et)
                        && matches!(inner.kind, ExprKind::Call { .. })
                        && self.expr_has_unbound_generic_ret(inner)
                    {
                        Some(self.sema.types.intern_ref(false, et))
                    } else {
                        None
                    };
                    let hi = self.check_expr(inner, inner_exp)?;
                    if let Some(box_inner) = self.sema.box_inner_ty(hi.ty) {
                        let ptr_ty = self.sema.types.intern_ptr(true, box_inner);
                        let ptr_expr = HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(hi),
                                field_idx: 0,
                                offset: 0,
                                is_packed: false,
                            },
                            ty: ptr_ty,
                            span,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ptr_expr),
                            },
                            ty: box_inner,
                            span,
                        });
                    }
                    if let Some(rc_inner) = self.sema.rc_inner_ty(hi.ty)
                        && let TypeKind::Struct(st) = self.sema.types.get(hi.ty).clone()
                        && let Some(rc_ptr_f) = st.fields.first()
                        && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                        && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                        && let Some((val_idx, val_field)) = ib
                            .fields
                            .iter()
                            .enumerate()
                            .find(|(_, f)| f.name == "value")
                    {
                        let ptr_expr = HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(hi),
                                field_idx: 0,
                                offset: 0,
                                is_packed: false,
                            },
                            ty: rc_ptr_f.ty,
                            span,
                        };
                        let deref_box = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ptr_expr),
                            },
                            ty: inner_box_ty,
                            span,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(deref_box),
                                field_idx: val_idx,
                                offset: val_field.offset,
                                is_packed: false,
                            },
                            ty: rc_inner,
                            span,
                        });
                    }
                    if let Some(elem) = self.sema.vec_elem_ty(hi.ty) {
                        let sl_ref = self.make_vec_slice_expr(hi, elem, false, span);
                        let sl_ty = self.sema.types.intern_slice(elem);
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(sl_ref),
                            },
                            ty: sl_ty,
                            span,
                        });
                    }
                    if self.sema.is_string_ty(hi.ty) {
                        let sref = self.make_string_str_expr(hi, span);
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(sref),
                            },
                            ty: TY_STR,
                            span,
                        });
                    }
                    if let Some(pointee) = self.sema.types.deref_inner(hi.ty) {
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(hi),
                            },
                            ty: pointee,
                            span,
                        });
                    }
                    if let Some((dref_call, target_ty)) =
                        self.try_call_deref_trait(hi.clone(), false, span)?
                    {
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span,
                        });
                    }
                    Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "cannot dereference non-pointer type `{}`",
                            self.sema.types.type_name(hi.ty)
                        ),
                    ))
                }
                UnaryOp::RawAddrOfConst | UnaryOp::RawAddrOfMut => {
                    let mutable = *op == UnaryOp::RawAddrOfMut;
                    let exp_inner = expected
                        .and_then(|t| self.sema.types.deref_inner(t))
                        .filter(|&ei| !self.sema.types.is_unsized(ei));
                    let deref_needs_ptr_hint = exp_inner.is_some()
                        && matches!(
                            &inner.kind,
                            ExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: sub,
                            } if matches!(
                                &sub.kind,
                                ExprKind::MethodCall { method, ty_args, .. }
                                    if matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                                        && ty_args.is_empty()
                            )
                        );
                    let field_base_needs_generic_hint = exp_inner.is_some()
                        && matches!(
                            &inner.kind,
                            ExprKind::Field { base, field: FieldName::Named(_) }
                                if matches!(
                                    &base.kind,
                                    ExprKind::Call { callee, .. }
                                        if matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                                if parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && self.sema.resolve_generic_fn_path(segs, self.mod_id).is_some()
                                        )
                                )
                        );
                    let hi = if mutable
                        && !deref_needs_ptr_hint
                        && !field_base_needs_generic_hint
                        && matches!(
                            inner.kind,
                            ExprKind::Index { .. }
                                | ExprKind::Field { .. }
                                | ExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    ..
                                }
                        ) {
                        self.check_mut_place_expr(inner)?
                    } else if exp_inner.is_none()
                        && let Some(dyn_item) = expected
                            .and_then(|e| self.sema.types.deref_inner(e))
                            .and_then(|ei| match self.sema.types.get(ei) {
                                TypeKind::DynTrait(dt) => dt
                                    .assoc_bindings
                                    .iter()
                                    .find(|(n, _)| n == "Item")
                                    .map(|(_, t)| *t),
                                _ => None,
                            })
                    {
                        self.check_iter_expr_with_item_hint(inner, dyn_item)?
                    } else {
                        self.check_expr(inner, exp_inner)?
                    };
                    let ptr_ty = self.sema.types.intern_ptr(mutable, hi.ty);
                    let raw = HirExpr {
                        kind: HirExprKind::Unary {
                            op: if mutable {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(hi),
                        },
                        ty: ptr_ty,
                        span,
                    };
                    if let Some(exp) = expected {
                        self.coerce_expr(raw, exp)
                    } else {
                        Ok(raw)
                    }
                }
                UnaryOp::AddrOf | UnaryOp::AddrOfMut => {
                    let mutable = *op == UnaryOp::AddrOfMut;
                    // Handle promoted `&const { ... }` inline const blocks directly.
                    if !mutable && matches!(inner.kind, ExprKind::ConstBlock(_)) {
                        let inner_exp = expected.and_then(|e| self.sema.types.deref_inner(e));
                        let prev_touched = self.sema.const_eval_touched_async;
                        self.sema.const_eval_touched_async = false;
                        if let Ok((icv, icty)) =
                            self.sema
                                .eval_const_expr(inner, inner_exp, self.mod_id, self.self_ty)
                            && self.sema.const_eval_touched_async
                            && !self.sema.async_layouts_finalized
                            && self.sema.const_eval_depth == 0
                        {
                            self.sema.const_eval_touched_async = prev_touched || true;
                            let sub = self.sema.subst_stack.last().cloned();
                            let gid = self.sema.register_deferred_async_const(
                                None,
                                &icv,
                                icty,
                                inner.as_ref().clone(),
                                self.mod_id,
                                self.self_ty,
                                sub,
                                span,
                            );
                            let ref_ty = self.sema.types.intern_ref(false, icty);
                            let he = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Global(gid),
                                        ty: icty,
                                        span: inner.span,
                                    }),
                                },
                                ty: ref_ty,
                                span,
                            };
                            return if let Some(exp) = expected {
                                self.coerce_expr(he, exp)
                            } else {
                                Ok(he)
                            };
                        }
                        self.sema.const_eval_touched_async = prev_touched;
                        let cexpr = Expr {
                            kind: ExprKind::Unary {
                                op: *op,
                                expr: inner.clone(),
                            },
                            span,
                        };
                        let (cv, cty) = self.sema.eval_const_expr(
                            &cexpr,
                            expected,
                            self.mod_id,
                            self.self_ty,
                        )?;
                        let he = self.const_val_to_hir(&cv, cty, span);
                        return if let Some(exp) = expected {
                            self.coerce_expr(he, exp)
                        } else {
                            Ok(he)
                        };
                    }
                    // Handle `&*x` / `&mut *x` for `String`, `Vec<T>`, and user `Deref`/`DerefMut`.
                    if let ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: sub,
                    } = &inner.kind
                    {
                        let sub_exp = if expr_needs_raw_ptr_hint(sub)
                            || matches!(
                                &sub.kind,
                                ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                            ) {
                            expected
                                .and_then(|e| self.sema.types.deref_inner(e))
                                .map(|p| self.sema.types.intern_ptr(mutable, p))
                        } else if let Some(exp_ty) = expected
                            && let Some(exp_pointee) = self.sema.types.deref_inner(exp_ty)
                            && let ExprKind::MethodCall {
                                receiver: mrecv,
                                method: mm,
                                ty_args: mta,
                                ..
                            } = &sub.kind
                            && mta.is_empty()
                            && let Some(rty_raw) = self.quick_infer_expr_ty(mrecv)
                        {
                            let deref_tid = self.sema.core_trait_id("ops", "Deref");
                            let mut cur = rty_raw;
                            let mut found_sub_exp = None;
                            for _ in 0..5 {
                                let base = self.sema.types.deref_inner(cur).unwrap_or(cur);
                                if let Some((_, _, fdecl, _, _, _)) = self
                                    .sema
                                    .find_generic_impl_method(base, mm)
                                    .or_else(|| self.sema.find_trait_impl_method(base, mm, None))
                                {
                                    if !fdecl.generics.is_empty()
                                        && let Some(TypeExpr {
                                            kind:
                                                TypeExprKind::Ref {
                                                    mutable: ret_mut, ..
                                                },
                                            ..
                                        }) = &fdecl.ret
                                    {
                                        found_sub_exp =
                                            Some(self.sema.types.intern_ref(*ret_mut, exp_pointee));
                                    }
                                    break;
                                }
                                let next = self
                                    .sema
                                    .box_inner_ty(base)
                                    .or_else(|| self.sema.rc_inner_ty(base))
                                    .or_else(|| {
                                        deref_tid.and_then(|dtid| {
                                            self.sema.resolve_assoc_type(base, Some(dtid), "Target")
                                        })
                                    });
                                let Some(nt) = next else {
                                    break;
                                };
                                if nt == cur || nt == base {
                                    break;
                                }
                                cur = nt;
                            }
                            found_sub_exp
                        } else {
                            None
                        };
                        let hsub = self.check_expr(sub, sub_exp)?;
                        if sub_exp.is_some()
                            && let Some(pointee) = self.sema.types.deref_inner(hsub.ty)
                        {
                            let derefed = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(hsub),
                                },
                                ty: pointee,
                                span: inner.span,
                            };
                            let raw = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: *op,
                                    expr: Box::new(derefed),
                                },
                                ty: self.sema.types.intern_ref(mutable, pointee),
                                span,
                            };
                            return if let Some(exp) = expected {
                                self.coerce_expr(raw, exp)
                            } else {
                                Ok(raw)
                            };
                        }
                        if self.sema.is_string_ty(hsub.ty) {
                            let sref = if mutable {
                                self.make_string_mut_str_expr(hsub, span)
                            } else {
                                self.make_string_str_expr(hsub, span)
                            };
                            return if let Some(exp) = expected {
                                self.coerce_expr(sref, exp)
                            } else {
                                Ok(sref)
                            };
                        }
                        if let Some(elem) = self.sema.vec_elem_ty(hsub.ty) {
                            let sl = self.make_vec_slice_expr(hsub, elem, mutable, span);
                            return if let Some(exp) = expected {
                                self.coerce_expr(sl, exp)
                            } else {
                                Ok(sl)
                            };
                        }
                        if self.sema.box_inner_ty(hsub.ty).is_none()
                            && self.sema.rc_inner_ty(hsub.ty).is_none()
                            && self.sema.types.deref_inner(hsub.ty).is_none()
                            && let Some((dref_call, _)) =
                                self.try_call_deref_trait(hsub.clone(), mutable, span)?
                        {
                            return if let Some(exp) = expected {
                                self.coerce_expr(dref_call, exp)
                            } else {
                                Ok(dref_call)
                            };
                        }
                    }
                    // Handle slicing expression `&arr[a..b]` or `&arr[r]` (first-class Range*).
                    if let ExprKind::Index { base, index } = &inner.kind {
                        if let ExprKind::Range {
                            start,
                            end,
                            inclusive,
                        } = &index.kind
                        {
                            return self.check_slice_expr(
                                base,
                                start.as_deref(),
                                end.as_deref(),
                                *inclusive,
                                mutable,
                                expected,
                                span,
                            );
                        }
                        if !is_untyped_int_expr(index)
                            && !expr_needs_inference_hint(index)
                            && let Ok(hi) = self.check_expr(index, None)
                            && let Some(sliced) =
                                self.try_check_slice_by_range_val(base, &hi, mutable, span)?
                        {
                            return if let Some(exp) = expected {
                                self.coerce_expr(sliced, exp)
                            } else {
                                Ok(sliced)
                            };
                        }
                    }
                    let exp_inner = expected
                        .and_then(|t| self.sema.types.deref_inner(t))
                        .and_then(|ei| {
                            if let TypeKind::Slice(elem) = self.sema.types.get(ei).clone()
                                && !self.sema.types.is_unsized(elem)
                                && let ExprKind::Block { block: vb, .. } = &inner.kind
                                && vb.tail.as_deref().is_some_and(|t| {
                                    super::is_var_path(t, "__vec_buf")
                                        || super::is_var_path(t, "__vec_lit")
                                        || super::is_var_path(t, "__v")
                                })
                                && let Some(vgid) = self.sema.core_vec_gid()
                            {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem)],
                                        span,
                                    )
                                    .ok();
                            }
                            if let Some((egid, emargs)) =
                                self.sema.mono_type_origin.get(&ei).cloned()
                                && self.sema.generic_types[egid.0 as usize].name == "IndexSlice"
                                && emargs.len() == 2
                                && let ExprKind::MethodCall {
                                    method, ty_args, ..
                                } = &inner.kind
                                && method == "collect"
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs, args: pargs },
                                    ..
                                })) = ty_args.first()
                                && pargs.len() == 2
                                && let Some(iv_gid) =
                                    self.sema.resolve_generic_type_path(segs, self.mod_id)
                                && self.sema.generic_types
                                    [self.unwrap_generic_type_alias(iv_gid).0 as usize]
                                    .name
                                    == "IndexVec"
                            {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(iv_gid, emargs, span)
                                    .ok();
                            }
                            let ok = (!self.sema.types.is_unsized(ei)
                                || matches!(
                                    inner.kind,
                                    ExprKind::Array(_)
                                        | ExprKind::ArrayRepeat { .. }
                                        | ExprKind::Closure { .. }
                                )
                                || ((matches!(
                                    self.sema.types.get(ei),
                                    TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                                ) || self.sema.closures.contains_key(&ei))
                                    && matches!(
                                        inner.kind,
                                        ExprKind::Call { .. }
                                            | ExprKind::MethodCall { .. }
                                            | ExprKind::Path { .. }
                                    )))
                                && !(matches!(
                                    inner.kind,
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        ..
                                    }
                                ) && !matches!(self.sema.types.get(ei), TypeKind::Ref { .. }));
                            ok.then_some(ei)
                        });
                    let exp_inner = exp_inner.or_else(|| {
                        if !mutable
                            && let Some(exp_ty) = expected
                            && let Some(ei) = self.sema.types.deref_inner(exp_ty)
                            && !matches!(self.sema.types.get(ei), TypeKind::DynTrait(_))
                        {
                            let pass_ref_exp = match &inner.kind {
                                ExprKind::Call { args: cargs, .. } => {
                                    !cargs
                                        .iter()
                                        .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                                        && self.expr_has_unbound_generic_ret(inner)
                                }
                                ExprKind::MethodCall {
                                    method,
                                    ty_args,
                                    args: margs,
                                    ..
                                } => method == "as_ref" && ty_args.is_empty() && margs.is_empty(),
                                _ => false,
                            };
                            if pass_ref_exp { Some(exp_ty) } else { None }
                        } else {
                            None
                        }
                    });
                    let deref_needs_ptr_hint = exp_inner.is_some()
                        && matches!(
                            &inner.kind,
                            ExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: sub,
                            } if matches!(
                                &sub.kind,
                                ExprKind::MethodCall { method, ty_args, .. }
                                    if matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                                        && ty_args.is_empty()
                            )
                        );
                    let field_base_needs_generic_hint = exp_inner.is_some()
                        && matches!(
                            &inner.kind,
                            ExprKind::Field { base, field: FieldName::Named(_) }
                                if matches!(
                                    &base.kind,
                                    ExprKind::Call { callee, .. }
                                        if matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                                if parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && self.sema.resolve_generic_fn_path(segs, self.mod_id).is_some()
                                        )
                                )
                        );
                    let hi = if mutable
                        && !deref_needs_ptr_hint
                        && !field_base_needs_generic_hint
                        && matches!(
                            inner.kind,
                            ExprKind::Index { .. }
                                | ExprKind::Field { .. }
                                | ExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    ..
                                }
                        ) {
                        self.check_mut_place_expr(inner)?
                    } else if exp_inner.is_none()
                        && let Some(dyn_item) = expected
                            .and_then(|e| self.sema.types.deref_inner(e))
                            .and_then(|ei| match self.sema.types.get(ei) {
                                TypeKind::DynTrait(dt) => dt
                                    .assoc_bindings
                                    .iter()
                                    .find(|(n, _)| n == "Item")
                                    .map(|(_, t)| *t),
                                _ => None,
                            })
                    {
                        self.check_iter_expr_with_item_hint(inner, dyn_item)?
                    } else {
                        self.check_expr(inner, exp_inner)?
                    };
                    if mutable {
                        self.validate_mut_place(&hi, true, span)?;
                    }
                    let ref_ty = self.sema.types.intern_ref(mutable, hi.ty);
                    // Simplify `&(*r)` / `&mut (*r)` when `r` already has the matching reference type
                    // (essential when `*r` is unsized, e.g. `&map[bounds]` via `Index::index`).
                    if let HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner_ref,
                    } = hi.kind
                    {
                        if let TypeKind::Ref {
                            mutable: rmut,
                            inner: rt,
                        } = self.sema.types.get(inner_ref.ty).clone()
                            && rt == hi.ty
                            && (!mutable || rmut)
                            && !matches!(
                                inner_ref.kind,
                                HirExprKind::Local(_)
                                    | HirExprKind::Global(_)
                                    | HirExprKind::Field { .. }
                                    | HirExprKind::UnionField { .. }
                                    | HirExprKind::Index { .. }
                            )
                        {
                            let raw = if rmut == mutable {
                                *inner_ref
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Cast { expr: inner_ref },
                                    ty: ref_ty,
                                    span,
                                }
                            };
                            return if let Some(exp) = expected {
                                self.coerce_expr(raw, exp)
                            } else {
                                Ok(raw)
                            };
                        }
                        let hi = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: inner_ref,
                            },
                            ty: hi.ty,
                            span: hi.span,
                        };
                        let raw = HirExpr {
                            kind: HirExprKind::Unary {
                                op: *op,
                                expr: Box::new(hi),
                            },
                            ty: ref_ty,
                            span,
                        };
                        return if let Some(exp) = expected {
                            self.coerce_expr(raw, exp)
                        } else {
                            Ok(raw)
                        };
                    }
                    // Rvalue static promotion for immutable borrows of pure constant rvalues.
                    let raw = if !mutable
                        && let Some(promoted) = self.try_promote_hir_rvalue_ref(&hi, ref_ty, span)
                    {
                        promoted
                    } else {
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: *op,
                                expr: Box::new(hi),
                            },
                            ty: ref_ty,
                            span,
                        }
                    };
                    if let Some(exp) = expected {
                        self.coerce_expr(raw, exp)
                    } else {
                        Ok(raw)
                    }
                }
            },
            ExprKind::Binary { op, lhs, rhs } => {
                self.check_binary_expr(*op, lhs, rhs, expected, span)
            }
            ExprKind::Assign { lhs, rhs } => {
                if self.is_destructuring_lhs(lhs) {
                    return self.check_destructuring_assign(lhs, rhs, span);
                }
                if let ExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: ptr_sub,
                } = &lhs.kind
                    && (matches!(
                        &ptr_sub.kind,
                        ExprKind::MethodCall { method, ty_args, .. }
                            if matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                                && ty_args.is_empty()
                    ) || matches!(
                        &ptr_sub.kind,
                        ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                    ))
                {
                    let hr = self.check_expr(rhs, None)?;
                    let hl = self.check_expr(lhs, Some(hr.ty))?;
                    self.check_assign_mutability(&hl, false, span)?;
                    let hr = self.coerce_expr(hr, hl.ty)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::Assign {
                            lhs: Box::new(hl),
                            rhs: Box::new(hr),
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
                let mut hl = self.check_mut_place_expr(lhs)?;
                let was_uninit = matches!(
                    hl.kind,
                    HirExprKind::Local(lid) if self.uninit_locals.contains(&lid)
                );
                self.check_assign_mutability(&hl, false, span)?;
                if was_uninit
                    && let HirExprKind::Local(lid) = hl.kind
                    && matches!(rhs.kind, ExprKind::Closure { .. })
                    && let TypeKind::FnPtr(fp) = self.sema.types.get(hl.ty).clone()
                {
                    self.uninit_locals.remove(&lid);
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((fp.params, Some(fp.ret)));
                    let hr_res = self.check_expr(rhs, None);
                    self.expected_closure_sig = prev_csig;
                    let hr = hr_res?;
                    if self.sema.closures.contains_key(&hr.ty) {
                        self.locals[lid.0 as usize].ty = hr.ty;
                        hl.ty = hr.ty;
                        return Ok(HirExpr {
                            kind: HirExprKind::Assign {
                                lhs: Box::new(hl),
                                rhs: Box::new(hr),
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                    let hr = self.coerce_expr(hr, hl.ty)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::Assign {
                            lhs: Box::new(hl),
                            rhs: Box::new(hr),
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
                if let HirExprKind::Local(lid) = hl.kind
                    && let Some(cgid) = self
                        .deferred_empty_vecs
                        .get(&lid)
                        .filter(|d| {
                            d.resolved_ty.is_none()
                                && Some(d.container_gid) == self.sema.core_option_gid()
                        })
                        .map(|d| d.container_gid)
                {
                    let hr = self.check_expr(rhs, None)?;
                    if self
                        .sema
                        .mono_type_origin
                        .get(&hr.ty)
                        .is_some_and(|(g, _)| *g == cgid)
                    {
                        let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                        let real_init = self.check_expr(&init_ast, Some(hr.ty))?;
                        self.locals[lid.0 as usize].ty = hr.ty;
                        hl.ty = hr.ty;
                        if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                            d.resolved_ty = Some(hr.ty);
                            d.resolved_init = Some(real_init);
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::Assign {
                                lhs: Box::new(hl),
                                rhs: Box::new(hr),
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                }
                let hr = self.check_expr(rhs, Some(hl.ty))?;
                let hr = self.coerce_expr(hr, hl.ty)?;
                Ok(HirExpr {
                    kind: HirExprKind::Assign {
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    ty: TY_UNIT,
                    span,
                })
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                let hl = self.check_mut_place_expr(lhs)?;
                self.check_assign_mutability(&hl, true, span)?;
                let rhs_is_ref = matches!(
                    rhs.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        ..
                    }
                );
                let r_exp = if matches!(op, BinOpKind::Shl | BinOpKind::Shr)
                    && self.sema.types.is_numeric(hl.ty)
                {
                    None
                } else if !self.sema.types.is_numeric(hl.ty) && hl.ty != TY_BOOL {
                    let same_generic_ctor =
                        self.sema
                            .mono_type_origin
                            .get(&hl.ty)
                            .is_some_and(|&(lgid, _)| {
                                let rhs_segs: Option<&[String]> = match &rhs.kind {
                                    ExprKind::Call { callee, .. } => match &callee.kind {
                                        ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } if parent_ty_args.is_empty() && ty_args.is_empty() => {
                                            Some(segs.as_slice())
                                        }
                                        _ => None,
                                    },
                                    ExprKind::StructLit { path, ty_args, .. }
                                        if ty_args.is_empty() =>
                                    {
                                        Some(path.as_slice())
                                    }
                                    _ => None,
                                };
                                rhs_segs.is_some_and(|s| {
                                    self.sema.resolve_generic_type_path(s, self.mod_id)
                                        == Some(lgid)
                                })
                            });
                    if same_generic_ctor {
                        Some(hl.ty)
                    } else if is_untyped_int_expr(rhs) || is_untyped_float_expr(rhs) {
                        let trait_hint = match op {
                            BinOpKind::Add => Some(("AddAssign", "add_assign")),
                            BinOpKind::Sub => Some(("SubAssign", "sub_assign")),
                            BinOpKind::Mul => Some(("MulAssign", "mul_assign")),
                            BinOpKind::Div => Some(("DivAssign", "div_assign")),
                            BinOpKind::Rem => Some(("RemAssign", "rem_assign")),
                            BinOpKind::BitAnd => Some(("BitAndAssign", "bitand_assign")),
                            BinOpKind::BitOr => Some(("BitOrAssign", "bitor_assign")),
                            BinOpKind::BitXor => Some(("BitXorAssign", "bitxor_assign")),
                            BinOpKind::Shl => Some(("ShlAssign", "shl_assign")),
                            BinOpKind::Shr => Some(("ShrAssign", "shr_assign")),
                            _ => None,
                        };
                        let want_int = is_untyped_int_expr(rhs);
                        trait_hint.and_then(|(tn, mn)| {
                            let req_t = self.resolve_core_ops_trait(tn);
                            let resolve_p1 =
                                |this: &mut Self,
                                 imp_sub: &SubstEnv,
                                 fdecl: &FnDecl,
                                 fn_mod: usize| {
                                    let FnParam::Typed { ty: p1_te, .. } = fdecl.params.get(1)?
                                    else {
                                        return None;
                                    };
                                    this.try_resolve_under(
                                        p1_te,
                                        fn_mod,
                                        Some(hl.ty),
                                        Some(imp_sub),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                };
                            let first_ty = self
                                .sema
                                .find_trait_impl_method(hl.ty, mn, req_t)
                                .and_then(|(_, imp_sub, fdecl, _, fn_mod, _)| {
                                    resolve_p1(self, &imp_sub, &fdecl, fn_mod)
                                });
                            let matches_kind = |types: &TypeTable, t: TypeId| {
                                if want_int {
                                    types.is_int(t)
                                } else {
                                    types.is_float(t)
                                }
                            };
                            if let Some(ft) = first_ty
                                && matches_kind(&self.sema.types, ft)
                            {
                                return Some(ft);
                            }
                            if let Some(rtid) = req_t {
                                let alt_bin_t = match op {
                                    BinOpKind::Add => {
                                        self.sema.core_trait_id("ops", "Add").map(|t| (t, "add"))
                                    }
                                    BinOpKind::Sub => {
                                        self.sema.core_trait_id("ops", "Sub").map(|t| (t, "sub"))
                                    }
                                    BinOpKind::Mul => {
                                        self.sema.core_trait_id("ops", "Mul").map(|t| (t, "mul"))
                                    }
                                    BinOpKind::Div => {
                                        self.sema.core_trait_id("ops", "Div").map(|t| (t, "div"))
                                    }
                                    BinOpKind::Rem => {
                                        self.sema.core_trait_id("ops", "Rem").map(|t| (t, "rem"))
                                    }
                                    _ => None,
                                };
                                let mut search_traits = vec![(rtid, mn)];
                                if let Some(at) = alt_bin_t {
                                    search_traits.push(at);
                                }
                                self.sema.sync_trait_impl_index();
                                for (stid, smn) in search_traits {
                                    let idxs = self
                                        .sema
                                        .trait_impls_by_trait
                                        .get(&stid)
                                        .cloned()
                                        .unwrap_or_default();
                                    for idx in idxs {
                                        let imp_target = self.sema.trait_impls[idx].resolved_target;
                                        if imp_target.is_some() && imp_target != Some(hl.ty) {
                                            continue;
                                        }
                                        let (imp_mod, target_te, generics) = {
                                            let imp = &self.sema.trait_impls[idx];
                                            (
                                                imp.mod_id,
                                                imp.block.target.clone(),
                                                imp.block.generics.clone(),
                                            )
                                        };
                                        let mut inf_t = BTreeMap::new();
                                        let mut inf_c = BTreeMap::new();
                                        if imp_target.is_none() {
                                            self.sema.unify_type_expr(
                                                &target_te, hl.ty, &generics, &mut inf_t,
                                                &mut inf_c, imp_mod, None,
                                            );
                                            let chk_sub = SubstEnv {
                                                types: inf_t.clone(),
                                                consts: inf_c.clone(),
                                                ..SubstEnv::default()
                                            };
                                            let matched = self.try_resolve_under(
                                                &target_te,
                                                imp_mod,
                                                None,
                                                Some(&chk_sub),
                                                &BTreeMap::new(),
                                                &BTreeMap::new(),
                                            ) == Some(hl.ty);
                                            if !matched {
                                                continue;
                                            }
                                        }
                                        let Some((fdecl, _, fn_mod, _)) =
                                            self.sema.lookup_trait_impl_or_default_method(
                                                &self.sema.trait_impls[idx],
                                                smn,
                                            )
                                        else {
                                            continue;
                                        };
                                        let imp_sub = SubstEnv {
                                            types: inf_t,
                                            consts: inf_c,
                                            ..SubstEnv::default()
                                        };
                                        if let Some(pt) = resolve_p1(self, &imp_sub, &fdecl, fn_mod)
                                            && matches_kind(&self.sema.types, pt)
                                        {
                                            return Some(pt);
                                        }
                                    }
                                }
                            }
                            first_ty
                        })
                    } else if expr_needs_inference_hint(rhs)
                        || self.expr_has_unbound_generic_ret(rhs)
                    {
                        let trait_hint = match op {
                            BinOpKind::Add => Some(("AddAssign", "add_assign")),
                            BinOpKind::Sub => Some(("SubAssign", "sub_assign")),
                            BinOpKind::Mul => Some(("MulAssign", "mul_assign")),
                            BinOpKind::Div => Some(("DivAssign", "div_assign")),
                            BinOpKind::Rem => Some(("RemAssign", "rem_assign")),
                            BinOpKind::BitAnd => Some(("BitAndAssign", "bitand_assign")),
                            BinOpKind::BitOr => Some(("BitOrAssign", "bitor_assign")),
                            BinOpKind::BitXor => Some(("BitXorAssign", "bitxor_assign")),
                            BinOpKind::Shl => Some(("ShlAssign", "shl_assign")),
                            BinOpKind::Shr => Some(("ShrAssign", "shr_assign")),
                            _ => None,
                        };
                        trait_hint.and_then(|(tn, mn)| {
                            let req_t = self.resolve_core_ops_trait(tn);
                            self.sema.find_trait_impl_method(hl.ty, mn, req_t).and_then(
                                |(_, imp_sub, fdecl, _, fn_mod, _)| {
                                    let FnParam::Typed { ty: p1_te, .. } = fdecl.params.get(1)?
                                    else {
                                        return None;
                                    };
                                    self.try_resolve_under(
                                        p1_te,
                                        fn_mod,
                                        Some(hl.ty),
                                        Some(&imp_sub),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                },
                            )
                        })
                    } else {
                        None
                    }
                } else if rhs_is_ref && self.sema.types.is_numeric(hl.ty) {
                    Some(self.sema.types.intern_ref(false, hl.ty))
                } else {
                    Some(hl.ty)
                };
                let mut hr = self.check_expr(rhs, r_exp)?;
                if !self.sema.types.is_numeric(hl.ty)
                    && hl.ty != TY_BOOL
                    && let Some(call) =
                        self.try_dispatch_compound_assign_trait(*op, hl.clone(), hr.clone(), span)?
                {
                    return Ok(call);
                }
                // Primitive numeric compound-assign accepts `&T` RHS (`x += &2i8`).
                if (self.sema.types.is_numeric(hl.ty) || hl.ty == TY_BOOL)
                    && let TypeKind::Ref { inner, .. } = self.sema.types.get(hr.ty).clone()
                    && (self.sema.types.is_numeric(inner) || inner == TY_BOOL)
                {
                    hr = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(hr),
                        },
                        ty: inner,
                        span: rhs.span,
                    };
                }
                let hr = if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                    hr
                } else {
                    self.coerce_expr(hr, hl.ty)?
                };
                Ok(HirExpr {
                    kind: HirExprKind::CompoundAssign {
                        op: *op,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    ty: TY_UNIT,
                    span,
                })
            }
            ExprKind::Cast { expr: inner, ty } => {
                let mut cast_iter_item_hint: Option<TypeId> = None;
                let pre_target = if !type_expr_has_infer(ty) {
                    self.sema.resolve_type(ty, self.mod_id, self.self_ty).ok()
                } else if let TypeExprKind::Path { segs, args: targs } = &ty.kind
                    && targs.len() == 1
                    && let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::DynTrait {
                                path: dpath,
                                args: dargs,
                                assoc_bindings,
                                fn_bound: None,
                            },
                        ..
                    }) = &targs[0]
                    && dargs.is_empty()
                    && dpath.last().map(String::as_str) == Some("Iterator")
                    && assoc_bindings.len() == 1
                    && assoc_bindings[0].0 == "Item"
                    && matches!(assoc_bindings[0].1.kind, TypeExprKind::Infer)
                    && let Some(box_gid) = self.sema.core_box_gid()
                    && self
                        .sema
                        .resolve_generic_type_path(segs, self.mod_id)
                        .is_some_and(|g| self.unwrap_generic_type_alias(g) == box_gid)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                    && let Some(item_ty) = expected
                        .and_then(|e| self.sema.box_inner_ty(e))
                        .and_then(|bi| match self.sema.types.get(bi) {
                            TypeKind::DynTrait(dt) if dt.trait_id == iter_tid.0 as usize => dt
                                .assoc_bindings
                                .iter()
                                .find(|(k, _)| k == "Item")
                                .map(|&(_, t)| t),
                            _ => None,
                        })
                        .or(self.rpit_iter_item)
                {
                    cast_iter_item_hint = Some(item_ty);
                    let dt_ty =
                        self.sema
                            .types
                            .intern_dyn_trait(crate::rust::types::DynTraitType {
                                trait_id: iter_tid.0 as usize,
                                name: self.sema.traits[iter_tid.0 as usize].decl.name.clone(),
                                type_args: Vec::new(),
                                assoc_bindings: vec![(String::from("Item"), item_ty)],
                                fn_sig: None,
                            });
                    self.sema
                        .instantiate_generic_type_mono(box_gid, vec![MonoArg::Type(dt_ty)], span)
                        .ok()
                } else {
                    None
                };
                let inner_hint = pre_target
                    .filter(|&t| {
                        (matches!(self.sema.types.get(t), TypeKind::FnPtr(_))
                            && (expr_is_closure_like(inner)
                                || matches!(inner.kind, ExprKind::Path { .. })))
                            || (self.sema.types.deref_inner(t).is_some_and(|di| {
                                matches!(
                                    self.sema.types.get(di),
                                    TypeKind::DynTrait(dt) if dt.fn_sig.is_some()
                                )
                            }) && expr_is_closure_like(inner))
                    })
                    .or_else(|| {
                        if let Some(pt) = pre_target
                            && let TypeKind::Ptr {
                                mutable,
                                inner: ptr_inner,
                            }
                            | TypeKind::Ref {
                                mutable,
                                inner: ptr_inner,
                            } = *self.sema.types.get(pt)
                            && !self.sema.types.is_unsized(ptr_inner)
                            && let ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr: ref_inner,
                            } = &inner.kind
                            && (expr_needs_inference_hint(ref_inner)
                                || self.expr_has_unbound_generic_ret(ref_inner))
                        {
                            Some(self.sema.types.intern_ref(mutable, ptr_inner))
                        } else if pre_target.is_none()
                            && type_expr_has_infer(ty)
                            && (matches!(ty.kind, TypeExprKind::FnPtr { .. })
                                || (matches!(ty.kind, TypeExprKind::Infer)
                                    && expected.is_some_and(|et| {
                                        matches!(self.sema.types.get(et), TypeKind::FnPtr(_))
                                    })))
                        {
                            expected
                        } else if let Some(pt) = pre_target
                            && matches!(self.sema.types.get(pt), TypeKind::Enum(_))
                            && expr_needs_inference_hint(inner)
                        {
                            Some(pt)
                        } else if let Some(pt) = pre_target
                            && matches!(self.sema.types.get(pt), TypeKind::Ptr { .. })
                            && self.expr_has_unbound_generic_ret(inner)
                        {
                            Some(pt)
                        } else {
                            None
                        }
                    });
                let inner_hint = if inner_hint.is_none()
                    && let Some(exp) = expected
                    && matches!(
                        &ty.kind,
                        TypeExprKind::Ptr { inner: pi, .. } if matches!(pi.kind, TypeExprKind::Infer)
                    )
                    && let TypeKind::Ptr { inner: exp_pi, .. } = *self.sema.types.get(exp)
                    && expr_needs_inference_hint(inner)
                {
                    match &inner.kind {
                        ExprKind::Unary {
                            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                            expr: ref_inner,
                        } => {
                            if matches!(&ref_inner.kind, ExprKind::Array(es) if es.is_empty())
                                && !self.sema.types.is_unsized(exp_pi)
                            {
                                let arr0 = self.sema.types.intern_array(exp_pi, 0);
                                Some(
                                    self.sema
                                        .types
                                        .intern_ref(matches!(op, UnaryOp::AddrOfMut), arr0),
                                )
                            } else {
                                None
                            }
                        }
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && !self.sema.types.is_unsized(exp_pi)
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.len() >= 2
                                            && segs.last().map(String::as_str) == Some("into_raw")
                                            && segs[segs.len() - 2] == "Box"
                                )
                                && matches!(
                                    &args[0].kind,
                                    ExprKind::MethodCall { method, ty_args, args: ma, .. }
                                        if method == "collect"
                                            && ty_args.is_empty()
                                            && ma.is_empty()
                                ) =>
                        {
                            None
                        }
                        _ => Some(exp),
                    }
                } else {
                    inner_hint
                };
                let hi = if let Some(item_ty) = cast_iter_item_hint
                    && inner_hint.is_none()
                {
                    let prev_arg0 = self
                        .pending_arg0_hint
                        .replace(super::PendingArgHint::IterItem(item_ty));
                    let res = self.check_expr(inner, None);
                    self.pending_arg0_hint = prev_arg0;
                    res?
                } else {
                    self.check_expr(inner, inner_hint)?
                };
                // `expr as &[_]` / `expr as &mut [_]` where `expr` derefs (via `Deref`/`DerefMut`
                // or `Vec`/`Box<[T]>`/`&[T; N]`) to a slice.
                if let TypeExprKind::Ref {
                    mutable: cast_mut,
                    inner: slice_te,
                } = &ty.kind
                    && let TypeExprKind::Slice(elem_te) = &slice_te.kind
                    && matches!(elem_te.kind, TypeExprKind::Infer)
                {
                    let mut cur = hi.clone();
                    for _ in 0..4 {
                        match self.sema.types.get(cur.ty).clone() {
                            TypeKind::Ref { inner: ri, .. } => {
                                match self.sema.types.get(ri).clone() {
                                    TypeKind::Slice(_) => {
                                        let tgt = self.sema.types.intern_ref(*cast_mut, ri);
                                        return self.coerce_expr(cur, tgt);
                                    }
                                    TypeKind::Array { elem, len } => {
                                        if len == 0 && expected.is_some() {
                                            break;
                                        }
                                        let sl = self.sema.types.intern_slice(elem);
                                        let tgt = self.sema.types.intern_ref(*cast_mut, sl);
                                        return self.coerce_expr(cur, tgt);
                                    }
                                    _ => {
                                        if let Some(elem) = self.sema.vec_elem_ty(ri) {
                                            let sl = self.sema.types.intern_slice(elem);
                                            let tgt = self.sema.types.intern_ref(*cast_mut, sl);
                                            return self.coerce_expr(cur, tgt);
                                        }
                                        if let Some(bi) = self.sema.box_inner_ty(ri)
                                            && matches!(self.sema.types.get(bi), TypeKind::Slice(_))
                                        {
                                            let tgt = self.sema.types.intern_ref(*cast_mut, bi);
                                            return self.coerce_expr(cur, tgt);
                                        }
                                        let deref_val = HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::Deref,
                                                expr: Box::new(cur),
                                            },
                                            ty: ri,
                                            span,
                                        };
                                        let Some((dref, _)) =
                                            self.try_call_deref_trait(deref_val, *cast_mut, span)?
                                        else {
                                            break;
                                        };
                                        cur = dref;
                                    }
                                }
                            }
                            _ => break,
                        }
                    }
                }
                let target = if let Some(pt) = pre_target {
                    pt
                } else if matches!(ty.kind, TypeExprKind::Infer) {
                    expected.unwrap_or(hi.ty)
                } else if type_expr_has_infer(ty) {
                    let seed = expected.unwrap_or(hi.ty);
                    self.resolve_partial_type_expr(ty, seed)?
                } else {
                    self.sema.resolve_type(ty, self.mod_id, self.self_ty)?
                };
                if hi.ty == target {
                    return Ok(HirExpr {
                        kind: HirExprKind::Cast { expr: Box::new(hi) },
                        ty: target,
                        span,
                    });
                }
                // `Box<Concrete>` as `Box<dyn Trait>`, `Box<[T; N]>` as `Box<[T]>`, `Box<dyn Sub>` as `Box<dyn Super>`.
                if let (Some(si), Some(ti)) = (
                    self.sema.box_inner_ty(hi.ty),
                    self.sema.box_inner_ty(target),
                ) && let Some(coerced) =
                    self.try_coerce_box(hi.clone(), si, target, ti, true, span)?
                {
                    return Ok(coerced);
                }
                // `Arc<Concrete>` / `Rc<Concrete>` / `Weak<Concrete>` as unsized / supertrait.
                if let (Some((sgid, _)), Some((tgid, _))) = (
                    self.sema.mono_type_origin.get(&hi.ty).cloned(),
                    self.sema.mono_type_origin.get(&target).cloned(),
                ) && sgid == tgid
                    && ((self.sema.rc_inner_ty(hi.ty).is_some()
                        && self.sema.rc_inner_ty(target).is_some())
                        || (self.sema.weak_inner_ty(hi.ty).is_some()
                            && self.sema.weak_inner_ty(target).is_some()))
                    && let Some(coerced) = self.try_coerce_rc_arc(hi.clone(), target, span)?
                {
                    return Ok(coerced);
                }
                // `Pin<Box<Concrete>>` as `Pin<Box<dyn Trait>>` / `Pin<&mut T>` as `Pin<&mut dyn Trait>`.
                if self.sema.pin_inner_ty(hi.ty).is_some()
                    && self.sema.pin_inner_ty(target).is_some()
                {
                    return self.coerce_expr(hi, target);
                }
                // Thin ref/ptr unsizing or fat-ptr upcasting to `dyn Trait`.
                if let (Some(si), Some(ti)) = (
                    self.sema.types.deref_inner(hi.ty),
                    self.sema.types.deref_inner(target),
                ) && matches!(self.sema.types.get(ti), TypeKind::DynTrait(_))
                {
                    if !self.sema.types.is_unsized(si) {
                        let vtable = self.sema.get_or_create_vtable(si, ti, span)?;
                        return Ok(HirExpr {
                            kind: HirExprKind::UnsizeToDyn {
                                expr: Box::new(hi),
                                vtable,
                            },
                            ty: target,
                            span,
                        });
                    }
                    if let Some(up) = self.try_build_dyn_upcast(hi.clone(), si, ti, target, span) {
                        return Ok(up);
                    }
                }
                // Non-capturing closure cast to function pointer: `(|x| ...) as fn(...) -> ...`.
                if self.sema.closures.contains_key(&hi.ty)
                    && matches!(self.sema.types.get(target), TypeKind::FnPtr(_))
                {
                    return self.coerce_expr(hi, target);
                }
                // Reference-to-reference casts (e.g. `node as &Node` where `node: &Arc<Node>`,
                // `&mut T as &T`, `&String as &str`, `&[T; N] as &[T]`) perform coercion rather
                // than a raw pointer bitcast.
                if matches!(self.sema.types.get(hi.ty), TypeKind::Ref { .. })
                    && matches!(self.sema.types.get(target), TypeKind::Ref { .. })
                    && let Ok(coerced) = self.coerce_expr(hi.clone(), target)
                {
                    return Ok(coerced);
                }
                Ok(HirExpr {
                    kind: HirExprKind::Cast { expr: Box::new(hi) },
                    ty: target,
                    span,
                })
            }
            ExprKind::Call { callee, args } => self.check_call_expr(callee, args, expected, span),
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } => self.check_method_call(receiver, method, ty_args, args, expected, span),
            ExprKind::Field { base, field } => self.check_field_expr(base, field, expected, span),
            ExprKind::Index { base, index } => {
                if let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = &index.kind
                {
                    return self.check_slice_expr(
                        base,
                        start.as_deref(),
                        end.as_deref(),
                        *inclusive,
                        false,
                        expected,
                        span,
                    );
                }
                let base_exp = if let Some(exp_ty) = expected
                    && let TypeKind::Array { .. } = self.sema.types.get(exp_ty).clone()
                    && let ExprKind::Field {
                        base: fb,
                        field: FieldName::Index(0),
                    } = &base.kind
                    && let ExprKind::MethodCall {
                        method,
                        ty_args,
                        args,
                        ..
                    } = &fb.kind
                    && method == "as_chunks"
                    && ty_args.is_empty()
                    && args.is_empty()
                {
                    let chunk_slice = self.sema.types.intern_slice(exp_ty);
                    Some(self.sema.types.intern_ref(false, chunk_slice))
                } else if let Some(exp_ty) = expected
                    && !self.sema.types.is_unsized(exp_ty)
                    && matches!(base.kind, ExprKind::Array(_) | ExprKind::ArrayRepeat { .. })
                {
                    Some(self.sema.types.intern_slice(exp_ty))
                } else if let Some(exp_ty) = expected
                    && !self.sema.types.is_unsized(exp_ty)
                    && (self.expr_has_unbound_generic_ret(base)
                        || matches!(
                            &base.kind,
                            ExprKind::Try(inner) if self.expr_has_unbound_generic_ret(inner)
                        )
                        || matches!(
                            &base.kind,
                            ExprKind::Call { args, .. }
                                if args.iter().any(|a| matches!(
                                    &a.kind,
                                    ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                                ))
                        ))
                {
                    let sl = self.sema.types.intern_slice(exp_ty);
                    Some(self.sema.types.intern_ref(false, sl))
                } else {
                    None
                };
                let hb = self.check_expr(base, base_exp)?;
                let hb_unwrapped = self.unwrap_indexable_container(hb.clone(), false, span);
                let elem_ty = match self.sema.types.get(hb_unwrapped.ty) {
                    TypeKind::Array { elem, .. } => Some(*elem),
                    TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => {
                        match self.sema.types.get(*inner) {
                            TypeKind::Slice(e) => Some(*e),
                            TypeKind::Array { elem, .. } => Some(*elem),
                            TypeKind::Str => Some(TY_U8),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                if let Some(elem_ty) = elem_ty {
                    let hi = self.check_expr(index, Some(TY_USIZE))?;
                    if let Some(sliced) =
                        self.try_check_slice_by_range_val(base, &hi, false, span)?
                    {
                        return Ok(sliced);
                    }
                    if !self.sema.types.is_int(hi.ty)
                        && let Some(indexed) =
                            self.try_call_index_trait(hb.clone(), index, false, span)?
                    {
                        return Ok(indexed);
                    }
                    let hi = self.coerce_expr(hi, TY_USIZE)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::Index {
                            base: Box::new(hb_unwrapped),
                            index: Box::new(hi),
                        },
                        ty: elem_ty,
                        span,
                    });
                }
                if let Some(indexed) = self.try_call_index_trait(hb.clone(), index, false, span)? {
                    return Ok(indexed);
                }
                let deref_recv = if let TypeKind::Ref { inner, .. } =
                    self.sema.types.get(hb.ty).clone()
                    && !self.sema.types.is_unsized(inner)
                {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(hb.clone()),
                        },
                        ty: inner,
                        span,
                    }
                } else {
                    hb.clone()
                };
                if let Some((dref_call, target_ty)) =
                    self.try_call_deref_trait(deref_recv, false, span)?
                {
                    let d_elem = match self.sema.types.get(target_ty) {
                        TypeKind::Slice(e) => Some(*e),
                        TypeKind::Array { elem, .. } => Some(*elem),
                        TypeKind::Str => Some(TY_U8),
                        _ => None,
                    };
                    if let Some(de) = d_elem {
                        let hi = self.check_expr(index, Some(TY_USIZE))?;
                        let hi = self.coerce_expr(hi, TY_USIZE)?;
                        return Ok(HirExpr {
                            kind: HirExprKind::Index {
                                base: Box::new(dref_call),
                                index: Box::new(hi),
                            },
                            ty: de,
                            span,
                        });
                    }
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("cannot index into `{}`", self.sema.types.type_name(hb.ty)),
                ))
            }
            ExprKind::Tuple(elems) => {
                if elems.is_empty() {
                    return Ok(HirExpr {
                        kind: HirExprKind::Unit,
                        ty: TY_UNIT,
                        span,
                    });
                }
                let exp_elems: Option<Vec<TypeId>> =
                    expected.and_then(|t| match self.sema.types.get(t) {
                        TypeKind::Tuple(tt) if tt.elems.len() == elems.len() => {
                            Some(tt.elems.clone())
                        }
                        _ => None,
                    });
                let mut h_elems: Vec<Option<HirExpr>> = vec![None; elems.len()];
                let mut tys: Vec<TypeId> = vec![TY_UNIT; elems.len()];
                let is_bare_unbounded = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } if parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && segs.last().map(String::as_str) == Some("Unbounded")
                    )
                };
                // Check non-`Bound::Unbounded` tuple elements first so `(Bound::Excluded(i), Bound::Unbounded)`
                // can infer `Bound<T>` for the sibling `Unbounded` variant.
                let partial_tup: Option<(usize, Vec<TypeExpr>, Option<SubstEnv>)> =
                    if exp_elems.is_none() {
                        self.expected_partial_ty
                            .clone()
                            .or_else(|| {
                                (self.scopes.len() <= 2)
                                    .then(|| self.partial_rpit_ret.clone())
                                    .flatten()
                            })
                            .and_then(|(m, te, sub)| match te.kind {
                                TypeExprKind::Tuple(pts) if pts.len() == elems.len() => {
                                    Some((m, pts, sub))
                                }
                                _ => None,
                            })
                    } else {
                        None
                    };
                let split_tok_elems: Option<Vec<TypeId>> =
                    if core::mem::replace(&mut self.split_tuple_try_ok, false)
                        && exp_elems.is_none()
                        && let Some(ok_t) = self.try_ok_hint
                        && let TypeKind::Tuple(tt) = self.sema.types.get(ok_t)
                        && tt.elems.len() == elems.len()
                    {
                        Some(tt.elems.clone())
                    } else {
                        None
                    };
                let mut sibling_bound_ty: Option<TypeId> = None;
                for pass in [false, true] {
                    for (i, e) in elems.iter().enumerate() {
                        let deferred =
                            exp_elems.is_none() && elems.len() == 2 && is_bare_unbounded(e);
                        if deferred != pass {
                            continue;
                        }
                        let et = exp_elems.as_ref().map(|v| v[i]).or(if deferred {
                            sibling_bound_ty
                        } else {
                            None
                        });
                        let prev_ep = if et.is_none()
                            && let Some((pm, ref pts, ref psub)) = partial_tup
                            && !matches!(pts[i].kind, TypeExprKind::Infer)
                        {
                            Some(self.expected_partial_ty.replace((
                                pm,
                                pts[i].clone(),
                                psub.clone(),
                            )))
                        } else {
                            None
                        };
                        let prev_tok_tup = if et.is_none()
                            && let Some(ref st_elems) = split_tok_elems
                        {
                            Some(self.try_ok_hint.replace(st_elems[i]))
                        } else if et.is_none()
                            && self.nom_parser_ie.is_some()
                            && let Some((pm, ref pts, ref psub)) = partial_tup
                            && !super::ast_util::type_expr_has_infer(&pts[i])
                            && let Some(el_ty) = self.try_resolve_under(
                                &pts[i],
                                pm,
                                self.self_ty,
                                psub.as_ref(),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            )
                        {
                            Some(self.try_ok_hint.replace(el_ty))
                        } else {
                            None
                        };
                        let he_res = self.check_expr(e, et);
                        if let Some(prev_tok) = prev_tok_tup {
                            self.try_ok_hint = prev_tok;
                        }
                        if let Some(prev) = prev_ep {
                            self.expected_partial_ty = prev;
                        }
                        let he = he_res?;
                        let he = if let Some(t) = et {
                            self.coerce_expr(he, t)?
                        } else {
                            he
                        };
                        if !pass
                            && elems.len() == 2
                            && matches!(
                                self.sema.types.get(he.ty),
                                TypeKind::Enum(et)
                                    if et.name == "Bound" || et.name.starts_with("Bound<")
                            )
                        {
                            sibling_bound_ty = Some(he.ty);
                        }
                        tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let h_elems: Vec<HirExpr> = h_elems.into_iter().map(Option::unwrap).collect();
                let tup_ty = self.sema.types.intern_tuple(tys);
                Ok(HirExpr {
                    kind: HirExprKind::TupleInit(h_elems),
                    ty: tup_ty,
                    span,
                })
            }
            ExprKind::Array(elems) => {
                let mut exp_elem = expected.and_then(|t| {
                    let inner = self.sema.types.deref_inner(t).unwrap_or(t);
                    match self.sema.types.get(inner) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => self.sema.vec_elem_ty(inner),
                    }
                });
                if elems.is_empty() {
                    let et = exp_elem.unwrap_or(TY_UNIT);
                    let arr_ty = self.sema.types.intern_array(et, 0);
                    return Ok(HirExpr {
                        kind: HirExprKind::ArrayInit(Vec::new()),
                        ty: arr_ty,
                        span,
                    });
                }
                let first_is_uninst_generic_assoc = matches!(
                    &elems[0].kind,
                    ExprKind::Path { segs, parent_ty_args, ty_args }
                        if segs.len() >= 2
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                                .is_some()
                );
                let is_unbound_as_ref = |e: &Expr| {
                    matches!(
                        &e.kind,
                        ExprKind::MethodCall {
                            method,
                            ty_args,
                            args,
                            ..
                        } if method == "as_ref" && ty_args.is_empty() && args.is_empty()
                    )
                };
                let has_untyped_closure_arg = |e: &Expr| -> bool {
                    fn walk(e: &Expr) -> bool {
                        match &e.kind {
                            ExprKind::Closure { params, .. } => params
                                .iter()
                                .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer)),
                            ExprKind::Call { args, .. } => args.iter().any(walk),
                            ExprKind::MethodCall { receiver, args, .. } => {
                                walk(receiver) || args.iter().any(walk)
                            }
                            _ => false,
                        }
                    }
                    walk(e)
                };
                let first_needs_hint = is_untyped_num_lit(&elems[0])
                    || expr_needs_inference_hint(&elems[0])
                    || self.expr_has_unbound_generic_ret(&elems[0])
                    || first_is_uninst_generic_assoc
                    || is_unbound_as_ref(&elems[0])
                    || has_untyped_closure_arg(&elems[0]);
                if exp_elem.is_none() && first_needs_hint {
                    let refs: Vec<&Expr> = elems.iter().filter(|e| !is_unbound_as_ref(e)).collect();
                    if !refs.is_empty() {
                        exp_elem = self.infer_common_array_elem_ty(&refs, span, true);
                    }
                }
                let mut prechecked: Option<(usize, HirExpr)> = None;
                if exp_elem.is_none()
                    && first_needs_hint
                    && let Some(ci) = (1..elems.len())
                        .find(|&i| {
                            !is_untyped_num_lit(&elems[i])
                                && !expr_needs_inference_hint(&elems[i])
                                && !self.expr_has_unbound_generic_ret(&elems[i])
                                && !is_unbound_as_ref(&elems[i])
                                && !has_untyped_closure_arg(&elems[i])
                        })
                        .or_else(|| {
                            has_untyped_closure_arg(&elems[0]).then(|| {
                                (1..elems.len()).find(|&i| {
                                    !is_untyped_num_lit(&elems[i])
                                        && !is_unbound_as_ref(&elems[i])
                                        && !has_untyped_closure_arg(&elems[i])
                                })
                            })?
                        })
                {
                    let hc = self.check_expr(&elems[ci], None)?;
                    if hc.ty != TY_NEVER {
                        exp_elem = Some(hc.ty);
                    }
                    prechecked = Some((ci, hc));
                }
                let first = self.check_expr(&elems[0], exp_elem)?;
                let mut ety = match exp_elem {
                    Some(et) if first.ty != et => {
                        if self.coerce_expr(first.clone(), et).is_ok() {
                            et
                        } else {
                            first.ty
                        }
                    }
                    Some(et) => et,
                    None => first.ty,
                };
                if exp_elem.is_none()
                    && elems.len() > 1
                    && let TypeKind::Ref {
                        mutable: false,
                        inner: fi,
                    } = *self.sema.types.get(ety)
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    && let Some(dt) = self.sema.resolve_assoc_type(fi, Some(deref_tid), "Target")
                    && dt != fi
                {
                    let deref_ref = self.sema.types.intern_ref(false, dt);
                    if elems[1..]
                        .iter()
                        .any(|e| self.quick_infer_expr_ty(e) == Some(deref_ref))
                    {
                        ety = deref_ref;
                    }
                }
                // Array-to-slice LUB coercion across array literal elements:
                // e.g. `[&[iov], &iovs[1..]]` where elem 0 is `&[T; 1]` and elem 1 is `&[T]`.
                if exp_elem.is_none()
                    && elems.len() > 1
                    && let TypeKind::Ref {
                        mutable: fm,
                        inner: fi,
                    } = self.sema.types.get(ety).clone()
                    && let TypeKind::Array { elem: fa, len: fl } = self.sema.types.get(fi).clone()
                {
                    let mut promote_slice = false;
                    let mut all_mut = fm;
                    for e in &elems[1..] {
                        if let Some(st) = self.quick_infer_expr_ty(e)
                            && let TypeKind::Ref {
                                mutable: sm,
                                inner: si,
                            } = self.sema.types.get(st).clone()
                        {
                            match self.sema.types.get(si).clone() {
                                TypeKind::Slice(sa) if sa == fa => {
                                    promote_slice = true;
                                    all_mut &= sm;
                                }
                                TypeKind::Array { elem: sa, len: sl } if sa == fa && sl != fl => {
                                    promote_slice = true;
                                    all_mut &= sm;
                                }
                                _ => {}
                            }
                        }
                    }
                    if promote_slice {
                        let sl_ty = self.sema.types.intern_slice(fa);
                        ety = self.sema.types.intern_ref(all_mut, sl_ty);
                    }
                }
                if exp_elem.is_none()
                    && elems.len() > 1
                    && let Some(ci) = self.sema.closures.get(&ety)
                    && ci.plain_fn.is_some()
                    && elems[1..]
                        .iter()
                        .any(|e| matches!(e.kind, ExprKind::Closure { .. }))
                {
                    let fp = FnPtrType {
                        params: ci.params.clone(),
                        ret: ci.ret,
                        is_c_abi: false,
                        is_variadic: false,
                    };
                    ety = self.sema.types.intern_fn_ptr(fp);
                }
                let mut out = vec![self.coerce_expr(first, ety)?];
                for (idx_e, e) in elems.iter().enumerate().skip(1) {
                    let he = if prechecked.as_ref().is_some_and(|(pi, _)| *pi == idx_e) {
                        prechecked.take().unwrap().1
                    } else {
                        self.check_expr(e, Some(ety))?
                    };
                    out.push(self.coerce_expr(he, ety)?);
                }
                let arr_ty = self.sema.types.intern_array(ety, out.len() as u64);
                Ok(HirExpr {
                    kind: HirExprKind::ArrayInit(out),
                    ty: arr_ty,
                    span,
                })
            }
            ExprKind::ArrayRepeat { value, count } => {
                let exp_elem = expected.and_then(|t| {
                    let inner = self.sema.types.deref_inner(t).unwrap_or(t);
                    match self.sema.types.get(inner) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => self.sema.vec_elem_ty(inner),
                    }
                });
                let hv = self.check_expr(value, exp_elem)?;
                let is_inferred_len = matches!(
                    &count.kind,
                    ExprKind::Path { segs, parent_ty_args, ty_args }
                        if segs.len() == 1
                            && segs[0] == "_"
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                );
                let len: i128 = if is_inferred_len
                    && let Some(exp_len) = expected.and_then(|t| {
                        let inner = self.sema.types.deref_inner(t).unwrap_or(t);
                        match self.sema.types.get(inner) {
                            TypeKind::Array { len, .. } => Some(*len as i128),
                            _ => None,
                        }
                    }) {
                    exp_len
                } else {
                    let (cnt_v, _) = self.sema.eval_const_expr(
                        count,
                        Some(TY_USIZE),
                        self.mod_id,
                        self.self_ty,
                    )?;
                    cnt_v.as_i128().ok_or_else(|| {
                        RustError::new(
                            Phase::Sema,
                            count.span,
                            "array repeat count must be constant integer",
                        )
                    })?
                };
                if len < 0 {
                    return Err(RustError::new(
                        Phase::Sema,
                        count.span,
                        "array repeat count cannot be negative",
                    ));
                }
                let arr_ty = self.sema.types.intern_array(hv.ty, len as u64);
                Ok(HirExpr {
                    kind: HirExprKind::ArrayRepeat {
                        value: Box::new(hv),
                        len: len as u64,
                    },
                    ty: arr_ty,
                    span,
                })
            }
            ExprKind::StructLit {
                path,
                ty_args,
                fields,
                base,
            } => self.check_struct_lit(path, ty_args, fields, base.as_deref(), expected, span),
            ExprKind::Closure {
                is_move,
                params,
                ret,
                body,
            } => self.check_closure_expr(*is_move, params, ret.as_deref(), body, expected, span),
            ExprKind::Async {
                is_move,
                ret,
                body,
                capture_all_locals,
            } => self.check_async_expr(
                *is_move,
                ret.as_deref(),
                body,
                *capture_all_locals,
                expected,
                span,
            ),
            ExprKind::FormatPrint {
                stderr,
                newline,
                fmt,
                args,
            } => self.check_format_print(*stderr, *newline, fmt, args, span),
            ExprKind::NakedAsm {
                templates,
                operands,
                options,
            } => self.check_naked_asm(templates, operands, options, span),
            ExprKind::InlineAsm {
                templates,
                operands,
                clobber_abis,
                options,
                ..
            } => self.check_inline_asm(templates, operands, clobber_abis, options, span),
            ExprKind::FormatWrite {
                target,
                newline,
                fmt,
                args,
            } => self.check_format_write(target, *newline, fmt, args, span),
            ExprKind::Try(inner) => self.check_try_expr(inner, expected, span),
            ExprKind::TryBlock { ty, body } => {
                self.check_try_block(ty.as_deref(), body, expected, span)
            }
            ExprKind::Panic { fmt, args } => self.check_panic_expr(fmt.as_deref(), args, span),
            ExprKind::OffsetOf { ty, fields } => {
                let off =
                    self.sema
                        .compute_offset_of(ty, fields, self.mod_id, self.self_ty, span)?;
                Ok(HirExpr {
                    kind: HirExprKind::IntLit(off as i128),
                    ty: TY_USIZE,
                    span,
                })
            }
            ExprKind::AssertEq {
                is_ne,
                lhs,
                rhs,
                msg,
            } => {
                let lhs_untyped = is_untyped_int_expr(lhs) || is_untyped_float_expr(lhs);
                let rhs_untyped = is_untyped_int_expr(rhs) || is_untyped_float_expr(rhs);
                let lhs_unbound = self.expr_has_unbound_generic_ret(lhs);
                let rhs_unbound = self.expr_has_unbound_generic_ret(rhs);
                let lhs_needs = lhs_untyped
                    || lhs_unbound
                    || (expr_needs_inference_hint(lhs)
                        && (!matches!(&lhs.kind, ExprKind::Path { .. }) || is_bare_none_path(lhs)));
                let rhs_needs = rhs_untyped
                    || rhs_unbound
                    || (expr_needs_inference_hint(rhs)
                        && (!matches!(&rhs.kind, ExprKind::Path { .. }) || is_bare_none_path(rhs)));
                let check_rhs_first = (is_bare_none_path(lhs) && !is_bare_none_path(rhs))
                    || (lhs_unbound && !rhs_unbound && !rhs_needs)
                    || (lhs_needs && !rhs_needs)
                    || (lhs_untyped && !rhs_untyped && self.quick_infer_expr_ty(rhs).is_some());
                let strip_mut_hint = |this: &mut Self, ty: TypeId, expr: &Expr| -> TypeId {
                    if let TypeKind::Ref {
                        mutable: true,
                        inner,
                    } = this.sema.types.get(ty).clone()
                        && !matches!(
                            expr.kind,
                            ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                ..
                            }
                        )
                    {
                        this.sema.types.intern_ref(false, inner)
                    } else {
                        ty
                    }
                };
                let empty_opt_arr_hint = |this: &mut Self, a: &Expr, b: &Expr| -> Option<TypeId> {
                    let ExprKind::Call { callee, args } = &b.kind else {
                        return None;
                    };
                    if args.len() != 1
                        || !matches!(&args[0].kind, ExprKind::Array(es) if es.is_empty())
                        || !matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                        )
                    {
                        return None;
                    }
                    let ExprKind::MethodCall { receiver, .. } = &a.kind else {
                        return None;
                    };
                    if !this.expr_has_unbound_generic_ret(a) {
                        return None;
                    }
                    let iter_ty = this.quick_infer_expr_ty(receiver)?;
                    let iter_tid = this.sema.core_trait_id("iter", "Iterator")?;
                    let item_ty = this
                        .sema
                        .resolve_assoc_type(iter_ty, Some(iter_tid), "Item")?;
                    let opt_gid = this.sema.core_option_gid()?;
                    let arr_ty = this.sema.types.intern_array(item_ty, 0);
                    this.sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(arr_ty)], span)
                        .ok()
                };
                let adapt_eq_hint = |this: &mut Self, ty: TypeId, expr: &Expr| -> TypeId {
                    let ty = strip_mut_hint(this, ty, expr);
                    let seq_et = if let Some(et) = this.sema.vec_elem_ty(ty) {
                        Some(et)
                    } else {
                        let inner = this.sema.types.deref_inner(ty).unwrap_or(ty);
                        if let Some(et) = this.sema.vec_elem_ty(inner) {
                            Some(et)
                        } else {
                            match this.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => None,
                            }
                        }
                    };
                    match &expr.kind {
                        ExprKind::Array(es)
                            if !es.is_empty()
                                && !matches!(
                                    this.sema.types.get(ty),
                                    TypeKind::Array { .. } | TypeKind::Slice(_)
                                )
                                && let Some(et) = seq_et =>
                        {
                            this.sema.types.intern_array(et, es.len() as u64)
                        }
                        ExprKind::ArrayRepeat { count, .. }
                            if !matches!(
                                this.sema.types.get(ty),
                                TypeKind::Array { .. } | TypeKind::Slice(_)
                            ) && let Some(et) = seq_et
                                && let Ok((cv, _)) = this.sema.eval_const_expr(
                                    count,
                                    Some(TY_USIZE),
                                    this.mod_id,
                                    this.self_ty,
                                )
                                && let Some(n) = cv.as_i128()
                                && n >= 0 =>
                        {
                            this.sema.types.intern_array(et, n as u64)
                        }
                        ExprKind::Unary {
                            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                            expr: inner,
                        } if let ExprKind::Array(es) = &inner.kind
                            && !es.is_empty()
                            && !matches!(
                                this.sema.types.get(ty),
                                TypeKind::Ref { inner: ri, .. }
                                    if matches!(
                                        this.sema.types.get(*ri),
                                        TypeKind::Array { .. } | TypeKind::Slice(_)
                                    )
                            )
                            && let Some(et) = seq_et =>
                        {
                            let arr = this.sema.types.intern_array(et, es.len() as u64);
                            this.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr)
                        }
                        ExprKind::Unary {
                            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                            expr: inner,
                        } if let ExprKind::ArrayRepeat { count, .. } = &inner.kind
                            && !matches!(
                                this.sema.types.get(ty),
                                TypeKind::Ref { inner: ri, .. }
                                    if matches!(
                                        this.sema.types.get(*ri),
                                        TypeKind::Array { .. } | TypeKind::Slice(_)
                                    )
                            )
                            && let Some(et) = seq_et
                            && let Ok((cv, _)) = this.sema.eval_const_expr(
                                count,
                                Some(TY_USIZE),
                                this.mod_id,
                                this.self_ty,
                            )
                            && let Some(n) = cv.as_i128()
                            && n >= 0 =>
                        {
                            let arr = this.sema.types.intern_array(et, n as u64);
                            this.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr)
                        }
                        ExprKind::Unary {
                            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                            expr: inner,
                        } if let ExprKind::Index { base, index } = &inner.kind
                            && matches!(index.kind, ExprKind::Range { .. })
                            && matches!(
                                base.kind,
                                ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                            )
                            && let Some(et) = seq_et =>
                        {
                            let sl = this.sema.types.intern_slice(et);
                            this.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, sl)
                        }
                        _ => {
                            let rhs_ctor_gid =
                                this.extract_unannotated_ctor_gid(expr).or_else(|| {
                                    let ExprKind::Block { block, .. } = &expr.kind else {
                                        return None;
                                    };
                                    let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &block.tail.as_deref()?.kind
                                    else {
                                        return None;
                                    };
                                    if segs.len() != 1
                                        || !parent_ty_args.is_empty()
                                        || !ty_args.is_empty()
                                    {
                                        return None;
                                    }
                                    let tname = &segs[0];
                                    block.stmts.iter().rev().find_map(|st| {
                                        let StmtKind::Let {
                                            pat,
                                            init: Some(ie),
                                            ..
                                        } = &st.kind
                                        else {
                                            return None;
                                        };
                                        matches!(
                                            &pat.kind,
                                            PatKind::Ident { name, subpat: None, .. }
                                                if name == tname
                                        )
                                        .then(|| this.extract_unannotated_ctor_gid(ie))
                                        .flatten()
                                    })
                                });
                            if let Some(ctor_gid) = rhs_ctor_gid
                                && this
                                    .sema
                                    .mono_type_origin
                                    .get(&ty)
                                    .map(|(g, _)| this.unwrap_generic_type_alias(*g))
                                    != Some(this.unwrap_generic_type_alias(ctor_gid))
                                && let Some(peq_tid) = this.sema.core_trait_id("cmp", "PartialEq")
                            {
                                let target_gid = this.unwrap_generic_type_alias(ctor_gid);
                                this.sema.sync_trait_impl_index();
                                let cands = this.sema.collect_trait_impl_candidates(peq_tid, ty);
                                let mut matched_rhs: Option<TypeId> = None;
                                let mut ambig = false;
                                for imp_idx in cands {
                                    let (imp_mod, block) = {
                                        let imp = &this.sema.trait_impls[imp_idx];
                                        (imp.mod_id, alloc::rc::Rc::clone(&imp.block))
                                    };
                                    let Some(GenericArg::Type(rhs_te)) = block
                                        .trait_path
                                        .as_ref()
                                        .and_then(|(_, targs)| targs.first())
                                    else {
                                        continue;
                                    };
                                    let Some(subst) = this.sema.match_impl_target(
                                        &block.generics,
                                        &block.target,
                                        ty,
                                        imp_mod,
                                    ) else {
                                        continue;
                                    };
                                    this.sema.push_subst(subst);
                                    let resolved =
                                        this.sema.resolve_type(rhs_te, imp_mod, Some(ty));
                                    this.sema.pop_subst();
                                    if let Ok(rhs_ty) = resolved
                                        && this
                                            .sema
                                            .mono_type_origin
                                            .get(&rhs_ty)
                                            .map(|(g, _)| this.unwrap_generic_type_alias(*g))
                                            == Some(target_gid)
                                    {
                                        if matched_rhs.is_some_and(|m| m != rhs_ty) {
                                            ambig = true;
                                            break;
                                        }
                                        matched_rhs = Some(rhs_ty);
                                    }
                                }
                                if !ambig && let Some(rhs_ty) = matched_rhs {
                                    return rhs_ty;
                                }
                            }
                            ty
                        }
                    }
                };
                let (hl, hr) = if let Some(h) = empty_opt_arr_hint(self, lhs, rhs)
                    .or_else(|| empty_opt_arr_hint(self, rhs, lhs))
                {
                    let hl = self.check_expr(lhs, Some(h))?;
                    let hr = self.check_expr(rhs, Some(h))?;
                    (hl, hr)
                } else if check_rhs_first {
                    let hr = self.check_expr(rhs, None)?;
                    let lhint = if lhs_needs {
                        Some(adapt_eq_hint(self, hr.ty, lhs))
                    } else {
                        None
                    };
                    let hl = match lhint {
                        Some(h) => self
                            .check_expr(lhs, Some(h))
                            .or_else(|_| self.check_expr(lhs, None))?,
                        None => self.check_expr(lhs, None)?,
                    };
                    (hl, hr)
                } else {
                    let lhs_parse_ok_hint = if (matches!(
                        &lhs.kind,
                        ExprKind::MethodCall { method, ty_args, args, .. }
                            if method == "parse" && ty_args.is_empty() && args.is_empty()
                    ) || (lhs_unbound
                        && matches!(
                            &lhs.kind,
                            ExprKind::Call { callee, .. }
                                if matches!(
                                    &callee.kind,
                                    ExprKind::Path { ty_args, .. } if ty_args.is_empty()
                                )
                        )))
                        && let ExprKind::Call {
                            callee,
                            args: rargs,
                        } = &rhs.kind
                        && rargs.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && segs.last().map(String::as_str) == Some("Ok")
                        ) {
                        self.quick_infer_expr_ty(&rargs[0])
                    } else {
                        None
                    };
                    let lhs_hint = if expr_needs_inference_hint(lhs) && !rhs_needs {
                        self.quick_infer_expr_ty(rhs)
                            .map(|t| adapt_eq_hint(self, t, lhs))
                    } else {
                        None
                    };
                    let prev_try_ok_assert = self.try_ok_hint;
                    if lhs_hint.is_none()
                        && let Some(ok_t) = lhs_parse_ok_hint
                    {
                        self.try_ok_hint = Some(ok_t);
                    }
                    let hl_res = match lhs_hint {
                        Some(h) => self
                            .check_expr(lhs, Some(h))
                            .or_else(|_| self.check_expr(lhs, None)),
                        None => self.check_expr(lhs, None),
                    };
                    self.try_ok_hint = prev_try_ok_assert;
                    let hl = hl_res?;
                    let rhint = if rhs_needs {
                        Some(adapt_eq_hint(self, hl.ty, rhs))
                    } else {
                        None
                    };
                    let hr = match rhint {
                        Some(h) => self
                            .check_expr(rhs, Some(h))
                            .or_else(|_| self.check_expr(rhs, None))?,
                        None => self.check_expr(rhs, None)?,
                    };
                    (hl, hr)
                };
                let (hl, hr) = match self.normalize_eq_operands(hl.clone(), hr.clone(), span) {
                    Ok(pair) => pair,
                    Err(norm_err) => {
                        let cmp_op = if *is_ne { BinOpKind::Ne } else { BinOpKind::Eq };
                        if let Ok(Some(cmp_call)) =
                            self.try_dispatch_cmp_trait(cmp_op, hl.clone(), hr.clone(), span)
                        {
                            return Ok(HirExpr {
                                kind: HirExprKind::AssertEq {
                                    is_ne: false,
                                    lhs: Box::new(cmp_call),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::BoolLit(true),
                                        ty: TY_BOOL,
                                        span,
                                    }),
                                    msg: msg.clone(),
                                },
                                ty: TY_UNIT,
                                span,
                            });
                        }
                        if let TypeKind::Ref { inner, .. } = self.sema.types.get(hr.ty).clone()
                            && let TypeKind::Array { elem, .. } = self.sema.types.get(inner).clone()
                        {
                            let sl = self.sema.types.intern_slice(elem);
                            let sl_ref = self.sema.types.intern_ref(false, sl);
                            if let Ok(hr_sl) = self.coerce_expr(hr.clone(), sl_ref)
                                && let Ok(Some(cmp_call)) =
                                    self.try_dispatch_cmp_trait(cmp_op, hl.clone(), hr_sl, span)
                            {
                                return Ok(HirExpr {
                                    kind: HirExprKind::AssertEq {
                                        is_ne: false,
                                        lhs: Box::new(cmp_call),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::BoolLit(true),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        msg: msg.clone(),
                                    },
                                    ty: TY_UNIT,
                                    span,
                                });
                            }
                        }
                        return Err(norm_err);
                    }
                };
                if self.should_dispatch_cmp_trait(hl.ty) {
                    let cmp_op = if *is_ne { BinOpKind::Ne } else { BinOpKind::Eq };
                    if let Ok(Some(cmp_call)) =
                        self.try_dispatch_cmp_trait(cmp_op, hl.clone(), hr.clone(), span)
                    {
                        return Ok(HirExpr {
                            kind: HirExprKind::AssertEq {
                                is_ne: false,
                                lhs: Box::new(cmp_call),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::BoolLit(true),
                                    ty: TY_BOOL,
                                    span,
                                }),
                                msg: msg.clone(),
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                }
                Ok(HirExpr {
                    kind: HirExprKind::AssertEq {
                        is_ne: *is_ne,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                        msg: msg.clone(),
                    },
                    ty: TY_UNIT,
                    span,
                })
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => self.check_range_value_expr(
                start.as_deref(),
                end.as_deref(),
                *inclusive,
                expected,
                span,
            ),
        }
    }

    fn check_field_expr(
        &mut self,
        base: &Expr,
        field: &FieldName,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        if let Some(fname) = super::super::closures::field_name_key(field)
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &base.kind
            && segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && self.lookup_local(&segs[0]).is_none()
            && let Some(hcap) = self.emit_captured_field_access(&segs[0], &fname, span)
        {
            return Ok(hcap);
        }
        let hb = if let (
            Some(exp),
            FieldName::Named(fname),
            ExprKind::Range {
                start,
                end,
                inclusive,
            },
        ) = (expected, field, &base.kind)
            && matches!(fname.as_str(), "start" | "end")
            && matches!(self.sema.types.get(exp), TypeKind::Int(_))
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops")
            && let Some(rname) = match (start.is_some(), end.is_some(), *inclusive) {
                (true, true, false) => Some("Range"),
                (true, true, true) => Some("RangeInclusive"),
                (true, false, false) => Some("RangeFrom"),
                (false, true, false) => Some("RangeTo"),
                (false, true, true) => Some("RangeToInclusive"),
                _ => None,
            }
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(exp)], span)
        {
            self.check_expr(base, Some(rty))?
        } else if let (
            Some(exp),
            FieldName::Index(0),
            ExprKind::MethodCall {
                method,
                ty_args,
                args,
                ..
            },
        ) = (expected, field, &base.kind)
            && method == "as_chunks"
            && ty_args.is_empty()
            && args.is_empty()
            && let TypeKind::Ref { inner: sl_ty, .. } = self.sema.types.get(exp).clone()
            && let TypeKind::Slice(arr_ty) = self.sema.types.get(sl_ty).clone()
            && let TypeKind::Array { elem, .. } = self.sema.types.get(arr_ty).clone()
        {
            let rem_slice = self.sema.types.intern_slice(elem);
            let rem_ref = self.sema.types.intern_ref(false, rem_slice);
            let tup_exp = self.sema.types.intern_tuple(vec![exp, rem_ref]);
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(0)) = (expected, field)
            && let Some(mut_byte_rem) = {
                let inner_opt = match &base.kind {
                    ExprKind::Try(inner) => Some(inner.as_ref()),
                    ExprKind::MethodCall {
                        receiver, method, ..
                    } if matches!(method.as_str(), "unwrap" | "expect") => Some(receiver.as_ref()),
                    _ => None,
                };
                inner_opt.and_then(|mut cur| {
                    while let ExprKind::MethodCall {
                        receiver, method, ..
                    } = &cur.kind
                        && matches!(method.as_str(), "map_err" | "ok_or" | "ok_or_else")
                    {
                        cur = receiver;
                    }
                    if let ExprKind::Call { callee, args } = &cur.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        match segs.last().map(String::as_str) {
                            Some(
                                "read_from_prefix" | "read_from_suffix" | "ref_from_prefix"
                                | "ref_from_suffix",
                            ) => Some(false),
                            Some("mut_from_prefix" | "mut_from_suffix") => Some(true),
                            _ => None,
                        }
                    } else {
                        None
                    }
                })
            }
        {
            let byte_slice = self.sema.types.intern_slice(TY_U8);
            let byte_ref = self.sema.types.intern_ref(mut_byte_rem, byte_slice);
            let tup_exp = self.sema.types.intern_tuple(vec![exp, byte_ref]);
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(fidx)) = (expected, field)
            && let Some((callee, cargs, is_try)) = match &base.kind {
                ExprKind::Call { callee, args } => Some((callee.as_ref(), args.as_slice(), false)),
                ExprKind::Try(inner) => match &inner.kind {
                    ExprKind::Call { callee, args } => {
                        Some((callee.as_ref(), args.as_slice(), true))
                    }
                    _ => None,
                },
                _ => None,
            }
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(tup_exp) = {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                let tup_elems: Option<Vec<TypeExpr>> = tpl.decl.ret.as_ref().and_then(|ret_te| {
                    let (_, exp_ret) = self.expand_type_alias_for_unify(tpl.mod_id, ret_te.clone());
                    if is_try {
                        if let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &exp_ret.kind
                            && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                            && (rargs.len() == 1 || rargs.len() == 2)
                            && let GenericArg::Type(ok_te) = &rargs[0]
                            && let TypeExprKind::Tuple(elems) = &ok_te.kind
                        {
                            Some(elems.clone())
                        } else {
                            None
                        }
                    } else if let TypeExprKind::Tuple(elems) = &exp_ret.kind {
                        Some(elems.clone())
                    } else {
                        None
                    }
                });
                if let Some(elems) = tup_elems
                    && (*fidx as usize) < elems.len()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let typed_params: Vec<&TypeExpr> = tpl
                        .decl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    for (ca, pte) in cargs.iter().zip(typed_params.iter()) {
                        if let Some(at) = self.quick_infer_expr_ty(ca) {
                            self.sema.unify_type_expr(
                                pte,
                                at,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    self.sema.unify_type_expr(
                        &elems[*fidx as usize],
                        exp,
                        &tpl.decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl.mod_id,
                        None,
                    );
                    let mut resolved = Vec::with_capacity(elems.len());
                    let mut ok = !inf_t.is_empty() || !inf_c.is_empty();
                    if ok {
                        for el in &elems {
                            if let Some(rt) =
                                self.try_resolve_under(el, tpl.mod_id, None, None, &inf_t, &inf_c)
                            {
                                resolved.push(rt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        Some(self.sema.types.intern_tuple(resolved))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        {
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(0)) = (expected, field)
            && let ExprKind::Try(inner) = &base.kind
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &inner.kind
            && !cargs.is_empty()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && segs.len() >= 2
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(tid) = self
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
            && self.sema.type_implements_trait(exp, tid)
            && let Some(rem_ty) = self.quick_infer_expr_ty(&cargs[0])
        {
            let tup_exp = self.sema.types.intern_tuple(vec![exp, rem_ty]);
            self.check_expr(base, Some(tup_exp))?
        } else if let (Some(exp), FieldName::Index(fidx)) = (expected, field)
            && let Some(tup_exp) = {
                let (mut cur, is_try) = match &base.kind {
                    ExprKind::Try(inner) => (inner.as_ref(), true),
                    ExprKind::MethodCall {
                        receiver, method, ..
                    } if matches!(method.as_str(), "unwrap" | "expect") => {
                        (receiver.as_ref(), true)
                    }
                    _ => (base, false),
                };
                if is_try {
                    while let ExprKind::MethodCall {
                        receiver, method, ..
                    } = &cur.kind
                        && matches!(
                            method.as_str(),
                            "map_err" | "ok_or" | "ok_or_else" | "context" | "with_context"
                        )
                    {
                        cur = receiver;
                    }
                }
                if let ExprKind::MethodCall {
                    receiver: m_recv,
                    method: m_name,
                    ty_args: m_ta,
                    args: m_args,
                } = &cur.kind
                    && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
                {
                    let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                    self.sema
                        .find_generic_impl_method(rty, m_name)
                        .or_else(|| self.sema.find_trait_impl_method(rty, m_name, None))
                        .and_then(|(_, imp_subst, fdecl, _, fn_mod, _)| {
                            let ret_te = fdecl.ret.as_ref()?;
                            let (umod, exp_ret) =
                                self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                            let tup_tes = if is_try {
                                if let TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                } = &exp_ret.kind
                                    && matches!(
                                        rsegs.last().map(String::as_str),
                                        Some("Result" | "Option")
                                    )
                                    && (rargs.len() == 1 || rargs.len() == 2)
                                    && let GenericArg::Type(ok_te) = &rargs[0]
                                    && let TypeExprKind::Tuple(tes) = &ok_te.kind
                                {
                                    tes.clone()
                                } else {
                                    return None;
                                }
                            } else if let TypeExprKind::Tuple(tes) = &exp_ret.kind {
                                tes.clone()
                            } else {
                                return None;
                            };
                            if (*fidx as usize) >= tup_tes.len() {
                                return None;
                            }
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            for (gp, ga) in fdecl.generics.iter().zip(m_ta.iter()) {
                                match (gp, ga) {
                                    (GenericParam::Type { name, .. }, GenericArg::Type(te))
                                        if !type_expr_has_infer(te) =>
                                    {
                                        if let Ok(t) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                        {
                                            inf_t.insert(name.clone(), t);
                                        }
                                    }
                                    (
                                        GenericParam::Const {
                                            name, ty: cty_te, ..
                                        },
                                        GenericArg::Const(ce),
                                    ) => {
                                        if let Ok(cty) =
                                            self.sema.resolve_type(cty_te, fn_mod, Some(rty))
                                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                ce,
                                                Some(cty),
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(v) = cv.as_i128()
                                        {
                                            inf_c.insert(name.clone(), (v, cty));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            let typed_params: Vec<&TypeExpr> = fdecl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            for (ca, pte) in m_args.iter().zip(typed_params.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(ca) {
                                    self.sema.unify_type_expr(
                                        pte,
                                        at,
                                        &fdecl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        fn_mod,
                                        Some(rty),
                                    );
                                }
                            }
                            let before = inf_t.len() + inf_c.len();
                            self.sema.unify_type_expr(
                                &tup_tes[*fidx as usize],
                                exp,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                fn_mod,
                                Some(rty),
                            );
                            if inf_t.len() + inf_c.len() == before && umod != fn_mod {
                                self.sema.unify_type_expr(
                                    &tup_tes[*fidx as usize],
                                    exp,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    umod,
                                    Some(rty),
                                );
                            }
                            if inf_t.is_empty() && inf_c.is_empty() {
                                return None;
                            }
                            let mut resolved = Vec::with_capacity(tup_tes.len());
                            for el in &tup_tes {
                                let rt = self
                                    .try_resolve_under(
                                        el,
                                        fn_mod,
                                        Some(rty),
                                        Some(&imp_subst),
                                        &inf_t,
                                        &inf_c,
                                    )
                                    .or_else(|| {
                                        (umod != fn_mod)
                                            .then(|| {
                                                self.try_resolve_under(
                                                    el,
                                                    umod,
                                                    Some(rty),
                                                    Some(&imp_subst),
                                                    &inf_t,
                                                    &inf_c,
                                                )
                                            })
                                            .flatten()
                                    })?;
                                resolved.push(rt);
                            }
                            Some(self.sema.types.intern_tuple(resolved))
                        })
                } else {
                    None
                }
            }
        {
            self.check_expr(base, Some(tup_exp))?
        } else if let (
            Some(exp),
            FieldName::Named(fname),
            ExprKind::MethodCall {
                receiver: m_recv,
                method: m_name,
                ty_args: m_ta,
                args: m_args,
            },
        ) = (expected, field, &base.kind)
            && m_ta.is_empty()
            && let Some(struct_exp) = {
                let mut b_hints: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &m_recv.kind
                    && segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(v) = self.param_trait_bound_hints.get(&segs[0])
                {
                    b_hints.extend(v.iter().cloned());
                }
                if b_hints.is_empty()
                    && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
                {
                    let mut cur = raw_rty;
                    loop {
                        if let Some(v) = self.ty_trait_bound_hints.get(&cur) {
                            b_hints.extend(v.iter().cloned());
                        }
                        if let Some(inner) = self.sema.types.deref_inner(cur) {
                            cur = inner;
                        } else {
                            break;
                        }
                    }
                }
                let mut out: Option<TypeId> = None;
                for (btid, bargs) in &b_hints {
                    if bargs.len() != 1 || bargs[0] != exp {
                        continue;
                    }
                    let (tmod, tdecl) = {
                        let tr = &self.sema.traits[btid.0 as usize];
                        (tr.mod_id, tr.decl.clone())
                    };
                    let Some(GenericParam::Type { name: g0, .. }) = tdecl.generics.first() else {
                        continue;
                    };
                    let Some(TraitItem::Fn(tf)) = tdecl.items.iter().find(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(f)
                                if f.name == *m_name && f.params.len() == m_args.len() + 1
                        )
                    }) else {
                        continue;
                    };
                    let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            },
                        ..
                    }) = tf.ret.as_ref()
                    else {
                        continue;
                    };
                    let Some(raw_sgid) = self.sema.resolve_generic_type_path(rsegs, tmod) else {
                        continue;
                    };
                    let sgid = self.unwrap_generic_type_alias(raw_sgid);
                    let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                    let GenericTypeKind::Struct(sd) = &stpl.kind else {
                        continue;
                    };
                    let StructKind::Named(sfs) = &sd.kind else {
                        continue;
                    };
                    let Some(fdecl) = sfs.iter().find(|f| f.name == *fname) else {
                        continue;
                    };
                    let r_mentions_g0 = rargs.iter().any(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) if segs.len() == 1 && args.is_empty() && segs[0] == *g0
                        )
                    });
                    if !r_mentions_g0 {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fdecl.ty,
                        exp,
                        &stpl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        stpl.mod_id,
                        None,
                    );
                    if inf_t.is_empty() && inf_c.is_empty() {
                        continue;
                    }
                    if let Ok((_, margs)) = self.finalize_generic_bindings(
                        &stpl.name,
                        &stpl.generics,
                        &inf_t,
                        &inf_c,
                        stpl.mod_id,
                        span,
                    ) && let Ok(inst) =
                        self.sema.instantiate_generic_type_mono(sgid, margs, span)
                    {
                        out = Some(inst);
                        break;
                    }
                }
                out
            }
        {
            self.check_expr(base, Some(struct_exp))?
        } else if let (Some(exp), FieldName::Named(fname), ExprKind::Call { callee, .. }) =
            (expected, field, &base.kind)
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(base_exp) = {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                tpl.decl.ret.as_ref().and_then(|ret_te| {
                    let (ref_mut, inner_te) = match &ret_te.kind {
                        TypeExprKind::Ref { mutable, inner } => (Some(*mutable), inner.as_ref()),
                        _ => (None, ret_te),
                    };
                    let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &inner_te.kind
                    else {
                        return None;
                    };
                    let sgid = self
                        .sema
                        .resolve_generic_type_path(rsegs, tpl.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))?;
                    let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                    let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &stpl.kind
                    else {
                        return None;
                    };
                    let StructKind::Named(nfs) = &sd.kind else {
                        return None;
                    };
                    let fdecl = nfs.iter().find(|f| f.name == *fname)?;
                    let mut st_inf_t = BTreeMap::new();
                    let mut st_inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fdecl.ty,
                        exp,
                        &stpl.generics,
                        &mut st_inf_t,
                        &mut st_inf_c,
                        stpl.mod_id,
                        None,
                    );
                    if st_inf_t.is_empty() && st_inf_c.is_empty() {
                        return None;
                    }
                    let mut fn_inf_t = BTreeMap::new();
                    let mut fn_inf_c = BTreeMap::new();
                    for (sgp, rga) in stpl.generics.iter().zip(rargs.iter()) {
                        if let (GenericParam::Type { name: sgname, .. }, GenericArg::Type(arg_te)) =
                            (sgp, rga)
                            && let Some(&concrete) = st_inf_t.get(sgname)
                        {
                            self.sema.unify_type_expr(
                                arg_te,
                                concrete,
                                &tpl.decl.generics,
                                &mut fn_inf_t,
                                &mut fn_inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    let resolved_inner = self.try_resolve_under(
                        inner_te, tpl.mod_id, None, None, &fn_inf_t, &fn_inf_c,
                    )?;
                    Some(match ref_mut {
                        Some(m) => self.sema.types.intern_ref(m, resolved_inner),
                        None => resolved_inner,
                    })
                })
            }
        {
            self.check_expr(base, Some(base_exp))?
        } else if let (Some(exp), FieldName::Index(tidx), ExprKind::Tuple(elems)) =
            (expected, field, &base.kind)
            && (*tidx as usize) < elems.len()
        {
            let mut out = Vec::with_capacity(elems.len());
            let mut tys = Vec::with_capacity(elems.len());
            for (i, e) in elems.iter().enumerate() {
                let he = self.check_expr(e, if i == *tidx as usize { Some(exp) } else { None })?;
                tys.push(he.ty);
                out.push(he);
            }
            let tty = self.sema.types.intern_tuple(tys);
            HirExpr {
                kind: HirExprKind::TupleInit(out),
                ty: tty,
                span: base.span,
            }
        } else if let (
            Some(exp),
            FieldName::Named(fnm),
            ExprKind::StructLit {
                path,
                ty_args,
                fields,
                base: sl_base,
            },
        ) = (expected, field, &base.kind)
        {
            self.check_struct_lit_with_field_hint(
                path,
                ty_args,
                fields,
                sl_base.as_deref(),
                None,
                Some((fnm.as_str(), exp)),
                base.span,
            )?
        } else if let Some(exp) = expected
            && let Some(gid) = {
                let mut cur = base;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => cur = inner,
                        ExprKind::MethodCall {
                            receiver, method, ..
                        } if matches!(
                            method.as_str(),
                            "ok_or" | "ok_or_else" | "unwrap" | "expect"
                        ) =>
                        {
                            cur = receiver;
                        }
                        ExprKind::Match { scrutinee, arms }
                            if arms
                                .iter()
                                .any(|a| matches!(&a.pat.kind, PatKind::Ident { .. })) =>
                        {
                            cur = scrutinee;
                        }
                        _ => break,
                    }
                }
                if let ExprKind::Call { callee, .. } = &cur.kind
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ..
                    } = &callee.kind
                    && segs.len() >= 2
                    && (parent_ty_args.is_empty()
                        || parent_ty_args
                            .iter()
                            .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))))
                {
                    self.sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                } else if let ExprKind::MethodCall { ty_args, .. } = &cur.kind
                    && ty_args.len() == 1
                    && let GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    }) = &ty_args[0]
                    && args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                {
                    self.sema.resolve_generic_type_path(segs, self.mod_id)
                } else {
                    None
                }
            }
        {
            let eff_gid = self.unwrap_generic_type_alias(gid);
            let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
            let field_te_opt = match (&tpl.kind, field) {
                (GenericTypeKind::Struct(sd), FieldName::Index(idx)) => match &sd.kind {
                    StructKind::Tuple(tfs) => tfs.get(*idx as usize).map(|f| f.ty.clone()),
                    _ => None,
                },
                (GenericTypeKind::Struct(sd), FieldName::Named(fnm)) => match &sd.kind {
                    StructKind::Named(nfs) => {
                        nfs.iter().find(|f| f.name == *fnm).map(|f| f.ty.clone())
                    }
                    _ => None,
                },
                _ => None,
            };
            let base_exp = if let Some(fte) = field_te_opt {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &fte,
                    exp,
                    &tpl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    tpl.mod_id,
                    None,
                );
                self.finalize_generic_bindings(
                    &tpl.name,
                    &tpl.generics,
                    &inf_t,
                    &inf_c,
                    tpl.mod_id,
                    span,
                )
                .ok()
                .and_then(|(_, margs)| {
                    self.sema
                        .instantiate_generic_type_mono(eff_gid, margs, span)
                        .ok()
                })
            } else {
                None
            };
            self.check_expr(base, base_exp)?
        } else if let (Some(exp), FieldName::Named(fnm)) = (expected, field)
            && fnm == "await"
            && let ExprKind::Call { callee, args } = &base.kind
            && args.len() == 1
            && matches!(args[0].kind, ExprKind::Closure { .. })
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.last().map(String::as_str) == Some("poll_fn")
            && !matches!(
                self.sema.types.get(exp),
                TypeKind::Enum(et)
                    if et.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1 && v.fields[0].ty == TY_UNIT)
            )
            && let Some(poll_gid) = self.sema.core_poll_gid()
            && let Ok(poll_exp) =
                self.sema
                    .instantiate_generic_type_mono(poll_gid, vec![MonoArg::Type(exp)], span)
        {
            let saved_csig = self.expected_closure_sig.clone();
            self.expected_closure_sig = Some((Vec::new(), Some(poll_exp)));
            let res = self.check_expr(base, None);
            self.expected_closure_sig = saved_csig;
            res?
        } else if let FieldName::Named(fnm) = field
            && fnm == "await"
            && let ExprKind::Call { callee, args } = &base.kind
            && args.is_empty()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.last().map(String::as_str) == Some("pending")
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            if let Some(exp) = expected
                && exp != TY_NEVER
                && let Some(pend_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("future"),
                        String::from("Pending"),
                    ],
                    self.mod_id,
                )
                && let Ok(pend_exp) = self.sema.instantiate_generic_type_mono(
                    pend_gid,
                    vec![MonoArg::Type(exp)],
                    span,
                )
            {
                self.check_expr(base, Some(pend_exp))?
            } else {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                let never_arg = [GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Never,
                    span,
                })];
                self.call_generic_fn_or_method(
                    MonoFnKey::Free(gfid),
                    tpl.mod_id,
                    tpl.file,
                    None,
                    &[],
                    None,
                    &tpl.decl,
                    &tpl.attrs,
                    &never_arg,
                    None,
                    args,
                    None,
                    base.span,
                )?
            }
        } else if let (Some(exp), FieldName::Named(fnm)) = (expected, field)
            && fnm == "await"
            && let ExprKind::Async {
                is_move,
                ret,
                body,
                capture_all_locals,
            } = &base.kind
        {
            self.check_async_expr_with_out(
                *is_move,
                ret.as_deref(),
                body,
                *capture_all_locals,
                None,
                Some(exp),
                base.span,
            )?
        } else if let (Some(exp), FieldName::Named(fnm)) = (expected, field)
            && fnm == "await"
        {
            let saved_rfo = self.arg_future_output;
            self.arg_future_output = Some(exp);
            let res = self.check_expr(base, None);
            self.arg_future_output = saved_rfo;
            res?
        } else {
            self.check_expr(base, None)?
        };
        self.check_field_on_hir(hb, base.span, field, false, span)
    }

    pub(super) fn check_field_on_hir(
        &mut self,
        mut hb: HirExpr,
        base_span: Span,
        field: &FieldName,
        mutable: bool,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Check `.await` before erroring when no field named `await` exists on the value.
        if let FieldName::Named(ref fnm) = *field
            && fnm == "await"
        {
            let has_await_field = match self.sema.types.get(hb.ty) {
                TypeKind::Struct(st) => st.fields.iter().any(|f| f.name == "await"),
                TypeKind::Union(ut) => ut.fields.iter().any(|f| f.name == "await"),
                _ => false,
            };
            if !has_await_field {
                if self.in_async {
                    return self.check_await_expr(hb, span);
                }
                if let Some(cm) = self.sema.core_mod_id
                    && let Some(&fmod) = self.sema.modules[cm].submodules.get("future")
                    && let Some(&gfid) = self.sema.modules[fmod].generic_fns.get("__await")
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    let mut inf_types = BTreeMap::new();
                    inf_types.insert(String::from("F"), hb.ty);
                    let fut_ty = hb.ty;
                    let fid = self.sema.instantiate_mono_fn(
                        MonoFnKey::Free(gfid),
                        vec![MonoArg::Type(fut_ty)],
                        tpl.mod_id,
                        tpl.file,
                        None,
                        &tpl.decl,
                        &tpl.attrs,
                        SubstEnv {
                            types: inf_types,
                            ..SubstEnv::default()
                        },
                        span,
                    )?;
                    let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                    return Ok(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: fid,
                            args: vec![hb],
                        },
                        ty: ret_ty,
                        span,
                    });
                }
            }
        }
        // Auto-deref through references `&T` / `&mut T`, `Box<T>`, `Rc<T>`, `Arc<T>`.
        let is_internal_ptr = matches!(
            field,
            FieldName::Named(n) if n == "__ptr" || n == "__rc_ptr" || n == "__arc_ptr"
        );
        loop {
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(hb.ty) {
                if self.sema.types.is_unsized(*inner)
                    && !matches!(self.sema.types.get(*inner), TypeKind::Struct(_))
                {
                    break;
                }
                let inner = *inner;
                hb = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hb),
                    },
                    ty: inner,
                    span: base_span,
                };
                continue;
            }
            if !is_internal_ptr {
                if let Some(box_in) = self.sema.box_inner_ty(hb.ty)
                    && (!self.sema.types.is_unsized(box_in)
                        || matches!(self.sema.types.get(box_in), TypeKind::Struct(_)))
                {
                    let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                    let ptr_expr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: 0,
                            offset: 0,
                            is_packed: false,
                        },
                        ty: ptr_ty,
                        span: base_span,
                    };
                    hb = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: box_in,
                        span: base_span,
                    };
                    continue;
                }
                if let Some(rc_in) = self.sema.rc_inner_ty(hb.ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(hb.ty).clone()
                    && let Some(rc_ptr_f) = st.fields.first()
                    && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                    && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                    && let Some((val_idx, val_field)) = ib
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == "value")
                {
                    let ptr_expr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: 0,
                            offset: 0,
                            is_packed: false,
                        },
                        ty: rc_ptr_f.ty,
                        span: base_span,
                    };
                    let deref_box = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: inner_box_ty,
                        span: base_span,
                    };
                    hb = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(deref_box),
                            field_idx: val_idx,
                            offset: val_field.offset,
                            is_packed: false,
                        },
                        ty: rc_in,
                        span: base_span,
                    };
                    continue;
                }
            }
            break;
        }
        let mut deref_steps = 0usize;
        loop {
            match self.sema.types.get(hb.ty).clone() {
                TypeKind::Ref { inner, .. }
                    if !self.sema.types.is_unsized(inner)
                        || matches!(self.sema.types.get(inner), TypeKind::Struct(_)) =>
                {
                    hb = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(hb),
                        },
                        ty: inner,
                        span: base_span,
                    };
                    continue;
                }
                TypeKind::Struct(st) => {
                    let target_name = match field {
                        FieldName::Named(n) => n.clone(),
                        FieldName::Index(i) => format!("{i}"),
                    };
                    if let Some((idx, fi)) = st
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == target_name)
                    {
                        // If a foreign newtype struct (e.g. `zeroize::Zeroizing<T>(T)`) has a
                        // private field at `idx` and implements `Deref`, auto-deref through it
                        // rather than hijacking access to the inner type's field (e.g. `.0`).
                        let is_foreign_private = self
                            .sema
                            .mono_type_origin
                            .get(&hb.ty)
                            .is_some_and(|&(gid, _)| {
                                let tpl = &self.sema.generic_types[gid.0 as usize];
                                let field_is_private = match &tpl.kind {
                                    GenericTypeKind::Struct(sd) => match &sd.kind {
                                        StructKind::Tuple(tfs) => {
                                            tfs.get(idx).is_some_and(|f| f.vis == Vis::Private)
                                        }
                                        StructKind::Named(nfs) => nfs
                                            .iter()
                                            .find(|f| f.name == target_name)
                                            .is_some_and(|f| f.vis == Vis::Private),
                                        StructKind::Unit => false,
                                    },
                                    _ => false,
                                };
                                if !field_is_private {
                                    return false;
                                }
                                let mut cur_m = self.mod_id;
                                loop {
                                    if cur_m == tpl.mod_id {
                                        return false;
                                    }
                                    match self.sema.modules[cur_m].parent {
                                        Some(p) => cur_m = p,
                                        None => return true,
                                    }
                                }
                            });
                        if is_foreign_private && deref_steps < 4 {
                            let allow_mut = mutable && self.hir_place_is_mutable(&hb);
                            if let Some((dref_call, target_ty)) =
                                self.try_call_deref_trait(hb.clone(), allow_mut, base_span)?
                                && (!self.sema.types.is_unsized(target_ty)
                                    || matches!(
                                        self.sema.types.get(target_ty),
                                        TypeKind::Struct(_)
                                    ))
                            {
                                deref_steps += 1;
                                hb = HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: Box::new(dref_call),
                                    },
                                    ty: target_ty,
                                    span: base_span,
                                };
                                continue;
                            }
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(hb),
                                field_idx: idx,
                                offset: fi.offset,
                                is_packed: st.repr.packed.is_some(),
                            },
                            ty: fi.ty,
                            span,
                        });
                    }
                    if !is_internal_ptr && deref_steps < 12 {
                        if let Some(box_in) = self.sema.box_inner_ty(hb.ty)
                            && (!self.sema.types.is_unsized(box_in)
                                || matches!(self.sema.types.get(box_in), TypeKind::Struct(_)))
                        {
                            let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                            let ptr_expr = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(hb),
                                    field_idx: 0,
                                    offset: 0,
                                    is_packed: false,
                                },
                                ty: ptr_ty,
                                span: base_span,
                            };
                            hb = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(ptr_expr),
                                },
                                ty: box_in,
                                span: base_span,
                            };
                            deref_steps += 1;
                            continue;
                        }
                        if let Some(rc_in) = self.sema.rc_inner_ty(hb.ty)
                            && let Some(rc_ptr_f) = st.fields.first()
                            && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                            && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                            && let Some((val_idx, val_field)) = ib
                                .fields
                                .iter()
                                .enumerate()
                                .find(|(_, f)| f.name == "value")
                        {
                            let ptr_expr = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(hb),
                                    field_idx: 0,
                                    offset: 0,
                                    is_packed: false,
                                },
                                ty: rc_ptr_f.ty,
                                span: base_span,
                            };
                            let deref_box = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(ptr_expr),
                                },
                                ty: inner_box_ty,
                                span: base_span,
                            };
                            hb = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(deref_box),
                                    field_idx: val_idx,
                                    offset: val_field.offset,
                                    is_packed: false,
                                },
                                ty: rc_in,
                                span: base_span,
                            };
                            deref_steps += 1;
                            continue;
                        }
                    }
                    let allow_mut = mutable && self.hir_place_is_mutable(&hb);
                    if deref_steps < 12
                        && let Some((dref_call, target_ty)) =
                            self.try_call_deref_trait(hb.clone(), allow_mut, base_span)?
                        && (!self.sema.types.is_unsized(target_ty)
                            || matches!(self.sema.types.get(target_ty), TypeKind::Struct(_)))
                    {
                        deref_steps += 1;
                        hb = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span: base_span,
                        };
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("no field `{target_name}` on struct `{}`", st.name),
                    ));
                }
                TypeKind::Union(ut) => {
                    let FieldName::Named(n) = field else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "union fields must be accessed by name",
                        ));
                    };
                    let Some((idx, fi)) = ut.fields.iter().enumerate().find(|(_, f)| f.name == *n)
                    else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!("no field `{n}` on union `{}`", ut.name),
                        ));
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::UnionField {
                            base: Box::new(hb),
                            field_idx: idx,
                        },
                        ty: fi.ty,
                        span,
                    });
                }
                TypeKind::Tuple(tt) => {
                    let FieldName::Index(idx) = field else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "tuple elements must be accessed by integer index",
                        ));
                    };
                    let i = *idx as usize;
                    if i >= tt.elems.len() {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "tuple index {i} out of bounds for tuple of length {}",
                                tt.elems.len()
                            ),
                        ));
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: i,
                            offset: tt.offsets[i],
                            is_packed: false,
                        },
                        ty: tt.elems[i],
                        span,
                    });
                }
                _ => {
                    let allow_mut = mutable && self.hir_place_is_mutable(&hb);
                    if deref_steps < 12
                        && let Some((dref_call, target_ty)) =
                            self.try_call_deref_trait(hb.clone(), allow_mut, base_span)?
                        && (!self.sema.types.is_unsized(target_ty)
                            || matches!(self.sema.types.get(target_ty), TypeKind::Struct(_)))
                    {
                        deref_steps += 1;
                        hb = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span: base_span,
                        };
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "field access on non-aggregate type `{}`",
                            self.sema.types.type_name(hb.ty)
                        ),
                    ));
                }
            }
        }
    }

    fn check_range_value_expr(
        &mut self,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let Some(core_mod) = self.sema.core_mod_id else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "range expression requires core library",
            ));
        };
        let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops") else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "missing `core::ops` for range expression",
            ));
        };
        let exp_idx = expected.and_then(|et| {
            if let Some((gid, args)) = self.sema.mono_type_origin.get(&et)
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "Range" | "RangeInclusive" | "RangeFrom" | "RangeTo" | "RangeToInclusive"
                )
                && let Some(MonoArg::Type(t)) = args.first()
            {
                Some(*t)
            } else if et == TY_USIZE {
                Some(TY_USIZE)
            } else {
                None
            }
        });
        match (start, end, inclusive) {
            (None, None, false) => {
                let rf_ty = *self.sema.modules[ops_mod]
                    .types
                    .get("RangeFull")
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing RangeFull"))?;
                Ok(HirExpr {
                    kind: HirExprKind::StructInit { fields: Vec::new() },
                    ty: rf_ty,
                    span,
                })
            }
            (Some(s), Some(e), inc) => {
                let s_needs = is_untyped_num_lit(s) || expr_needs_inference_hint(s);
                let e_needs = is_untyped_num_lit(e) || expr_needs_inference_hint(e);
                let check_end_first = exp_idx.is_none()
                    && ((is_untyped_num_lit(s) && !is_untyped_num_lit(e)) || (s_needs && !e_needs));
                let (hs, he, ity) = if check_end_first {
                    let he = self.check_expr(e, None)?;
                    let ity = he.ty;
                    let hs = self.check_expr(s, Some(ity))?;
                    let hs = self.coerce_expr(hs, ity)?;
                    (hs, he, ity)
                } else {
                    let hs = self.check_expr(s, exp_idx)?;
                    let ity = hs.ty;
                    let he = self.check_expr(e, Some(ity))?;
                    let he = self.coerce_expr(he, ity)?;
                    (hs, he, ity)
                };
                let gname = if inc { "RangeInclusive" } else { "Range" };
                let gid = *self.sema.modules[ops_mod]
                    .generic_types
                    .get(gname)
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing Range type"))?;
                let rty =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ity)], span)?;
                let mut fields = vec![(0, hs), (1, he)];
                if inc {
                    fields.push((
                        2,
                        HirExpr {
                            kind: HirExprKind::BoolLit(false),
                            ty: TY_BOOL,
                            span,
                        },
                    ));
                }
                Ok(HirExpr {
                    kind: HirExprKind::StructInit { fields },
                    ty: rty,
                    span,
                })
            }
            (Some(s), None, false) => {
                let hs = self.check_expr(s, exp_idx)?;
                let ity = hs.ty;
                let gid = *self.sema.modules[ops_mod]
                    .generic_types
                    .get("RangeFrom")
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing RangeFrom"))?;
                let rty =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ity)], span)?;
                Ok(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![(0, hs)],
                    },
                    ty: rty,
                    span,
                })
            }
            (None, Some(e), inc) => {
                let he = self.check_expr(e, exp_idx)?;
                let ity = he.ty;
                let gname = if inc { "RangeToInclusive" } else { "RangeTo" };
                let gid = *self.sema.modules[ops_mod]
                    .generic_types
                    .get(gname)
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing RangeTo type"))?;
                let rty =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ity)], span)?;
                Ok(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![(0, he)],
                    },
                    ty: rty,
                    span,
                })
            }
            _ => Err(RustError::new(
                Phase::Sema,
                span,
                "invalid inclusive range without end bound",
            )),
        }
    }

    /// Infer a common expected type across `if / else if / else` branches when
    /// `expected` is `None`:
    /// 1) Sibling `Ok(v)` / `Err(e)` branches -> `Result<V, E>` (e.g. `syscall!`).
    /// 2) Sibling tuple branches with complementary `None` / `Vec::new()` slots
    ///    -> `(T0, T1, ...)` (e.g. `(None, text)` vs `(Some(patch), text)`).
    pub(super) fn instantiate_collect_container(
        &mut self,
        tgid: GenericTypeId,
        elem_ty: TypeId,
        span: Span,
    ) -> Option<TypeId> {
        let eff_tgid = self.unwrap_generic_type_alias(tgid);
        let eff_name = self.sema.generic_types[eff_tgid.0 as usize].name.clone();
        let (tmod, tgens) = {
            let tpl = &self.sema.generic_types[tgid.0 as usize];
            (tpl.mod_id, tpl.generics.clone())
        };
        let is_map = matches!(
            eff_name.as_str(),
            "BTreeMap" | "HashMap" | "IndexMap" | "UnordMap"
        );
        let mut margs = if is_map {
            let TypeKind::Tuple(tt) = self.sema.types.get(elem_ty) else {
                return None;
            };
            if tt.elems.len() != 2 {
                return None;
            }
            vec![MonoArg::Type(tt.elems[0]), MonoArg::Type(tt.elems[1])]
        } else if matches!(eff_name.as_str(), "Box" | "Rc" | "Arc") {
            let slice_ty = self.sema.types.intern_slice(elem_ty);
            vec![MonoArg::Type(slice_ty)]
        } else {
            vec![MonoArg::Type(elem_ty)]
        };
        let skip_n = margs.len();
        for gp in tgens.iter().skip(skip_n) {
            if let GenericParam::Type {
                default: Some(def_te),
                ..
            } = gp
                && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
            {
                margs.push(MonoArg::Type(dt));
            } else {
                return None;
            }
        }
        self.sema
            .instantiate_generic_type_mono(tgid, margs, span)
            .ok()
    }

    fn infer_collect_vs_empty_match_ty(
        &mut self,
        items: &[(&Pat, Option<&Block>, &Expr)],
        sty: TypeId,
        span: Span,
    ) -> Option<TypeId> {
        let mut container_gid: Option<GenericTypeId> = None;
        let mut collect_elem: Option<TypeId> = None;
        for &(pat, blk_opt, expr_item) in items {
            if container_gid.is_none()
                && let Some(gid) = self.extract_unannotated_ctor_gid(expr_item)
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "Vec"
                        | "HashSet"
                        | "BTreeSet"
                        | "VecDeque"
                        | "BinaryHeap"
                        | "IndexSet"
                        | "UnordSet"
                        | "BTreeMap"
                        | "HashMap"
                        | "IndexMap"
                )
            {
                container_gid = Some(gid);
            }
            if collect_elem.is_none()
                && let ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = &expr_item.kind
                && method == "collect"
                && ty_args.is_empty()
                && args.is_empty()
            {
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(pat, sty, "");
                if let Some(b) = blk_opt {
                    for st in &b.stmts {
                        if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                            let bty = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie))
                                });
                            if let Some(bt) = bty {
                                self.push_pat_hint_bindings(pat, bt, "");
                            }
                        }
                    }
                }
                collect_elem = self.infer_for_iter_elem_ty(receiver, false);
                self.hint_env.truncate(mark);
            }
        }
        let (tgid, et) = (container_gid?, collect_elem?);
        self.instantiate_collect_container(tgid, et, span)
    }

    fn infer_if_branches_expected(
        &mut self,
        then_blk: &Block,
        else_expr: &Expr,
        span: Span,
    ) -> Option<TypeId> {
        self.infer_if_branches_expected_with_seed(then_blk, else_expr, &[], span)
    }

    pub(super) fn infer_if_branches_expected_with_seed(
        &mut self,
        then_blk: &Block,
        else_expr: &Expr,
        seed_slots: &[Option<TypeId>],
        span: Span,
    ) -> Option<TypeId> {
        self.infer_if_branches_expected_with_seed_cond(None, then_blk, else_expr, seed_slots, span)
    }

    fn infer_if_branches_expected_with_seed_cond(
        &mut self,
        outer_let_cond: Option<&Expr>,
        then_blk: &Block,
        else_expr: &Expr,
        seed_slots: &[Option<TypeId>],
        span: Span,
    ) -> Option<TypeId> {
        #[derive(Clone, Copy)]
        enum BranchEnv<'b> {
            Stmts(&'b [Stmt]),
            IfLet(&'b Pat, &'b Expr),
            IfCond(&'b Expr),
            ShadowCond(&'b Expr),
            MapParam(&'b Pat, &'b Expr),
        }
        fn collect_branches<'b>(
            envs: Vec<BranchEnv<'b>>,
            expr: &'b Expr,
            out: &mut Vec<(Vec<BranchEnv<'b>>, &'b Expr)>,
            depth: usize,
        ) {
            if depth >= 8 {
                out.push((envs, expr));
                return;
            }
            match &expr.kind {
                ExprKind::Block { block, .. } => {
                    if let Some(t) = block.tail.as_deref() {
                        let mut next = envs;
                        if !block.stmts.is_empty() {
                            next.push(BranchEnv::Stmts(&block.stmts));
                        }
                        collect_branches(next, t, out, depth + 1);
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk: tb,
                    else_expr: Some(ee),
                    ..
                } => {
                    if let Some(t) = tb.tail.as_deref() {
                        let mut next = envs.clone();
                        if expr_contains_let(cond) {
                            next.push(BranchEnv::IfCond(cond));
                        }
                        if !tb.stmts.is_empty() {
                            next.push(BranchEnv::Stmts(&tb.stmts));
                        }
                        collect_branches(next, t, out, depth + 1);
                    }
                    collect_branches(envs, ee, out, depth + 1);
                }
                ExprKind::IfLet {
                    pat,
                    scrutinee,
                    then_blk: tb,
                    else_expr: Some(ee),
                } => {
                    if let Some(t) = tb.tail.as_deref() {
                        let mut next = envs.clone();
                        next.push(BranchEnv::IfLet(pat, scrutinee));
                        if !tb.stmts.is_empty() {
                            next.push(BranchEnv::Stmts(&tb.stmts));
                        }
                        collect_branches(next, t, out, depth + 1);
                    }
                    collect_branches(envs, ee, out, depth + 1);
                }
                ExprKind::Try(inner)
                    if let ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } = &inner.kind
                        && method == "map"
                        && args.len() == 1
                        && let ExprKind::Closure { params, body, .. } = &args[0].kind
                        && params.len() == 1 =>
                {
                    let mut next = envs;
                    next.push(BranchEnv::MapParam(&params[0].pat, receiver));
                    collect_branches(next, body, out, depth + 1);
                }
                _ => out.push((envs, expr)),
            }
        }
        let mut branches: Vec<(Vec<BranchEnv<'_>>, &Expr)> = Vec::new();
        if let Some(t) = then_blk.tail.as_deref() {
            let init_envs = if then_blk.stmts.is_empty() {
                Vec::new()
            } else {
                vec![BranchEnv::Stmts(then_blk.stmts.as_slice())]
            };
            collect_branches(init_envs, t, &mut branches, 0);
        }
        let else_init_envs = match outer_let_cond {
            Some(c) => vec![BranchEnv::ShadowCond(c)],
            None => Vec::new(),
        };
        collect_branches(else_init_envs, else_expr, &mut branches, 0);
        // Filter out unconditionally diverging branches (`return ...`, `break`, `continue`).
        let live: Vec<(Vec<BranchEnv<'_>>, &Expr)> = branches
            .into_iter()
            .filter(|(_, e)| {
                !matches!(
                    e.kind,
                    ExprKind::Return { .. }
                        | ExprKind::Break { .. }
                        | ExprKind::Continue { .. }
                        | ExprKind::Panic { .. }
                )
            })
            .collect();
        if live.len() < 2 {
            return None;
        }

        // Helper to push local `let` and `if let` types from a branch's statements into `hint_env`.
        fn push_branch_lets(this: &mut BodyChecker<'_>, envs: &[BranchEnv<'_>]) {
            for &env in envs {
                match env {
                    BranchEnv::IfLet(pat, scrutinee) => {
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, "");
                        }
                    }
                    BranchEnv::IfCond(cond) => {
                        this.push_cond_let_bindings(cond, "");
                    }
                    BranchEnv::ShadowCond(cond) => {
                        fn shadow_cond_lets(this: &mut BodyChecker<'_>, c: &Expr) {
                            match &c.kind {
                                ExprKind::Let { pat, .. } => {
                                    this.push_pat_shadow_none(pat, "");
                                }
                                ExprKind::Binary {
                                    op: BinOpKind::LogAnd,
                                    lhs,
                                    rhs,
                                } => {
                                    shadow_cond_lets(this, lhs);
                                    shadow_cond_lets(this, rhs);
                                }
                                _ => {}
                            }
                        }
                        shadow_cond_lets(this, cond);
                    }
                    BranchEnv::MapParam(pat, recv) => {
                        if let Some(rty) = this.quick_infer_expr_ty(recv)
                            && let TypeKind::Enum(et) = this.sema.types.get(rty).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                        {
                            this.push_pat_hint_bindings(pat, ok_v.fields[0].ty, "");
                        }
                    }
                    BranchEnv::Stmts(stmts) => {
                        for st in stmts {
                            if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                let bty = ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| {
                                            let is_untyped_vec = matches!(
                                                &ie.kind,
                                                ExprKind::Block { block: vb, .. }
                                                    if vb.tail.as_deref().is_some_and(|t| {
                                                        super::is_var_path(t, "__v")
                                                            || super::is_var_path(t, "__vec_lit")
                                                            || super::is_var_path(t, "__vec_buf")
                                                    })
                                            )
                                                && super::ast_util::expr_has_untyped_num_lit(ie);
                                            if is_untyped_vec {
                                                None
                                            } else {
                                                this.quick_infer_expr_ty_ex(ie, false)
                                            }
                                        })
                                    });
                                if let Some(bt) = bty {
                                    this.push_pat_hint_bindings(pat, bt, "");
                                } else {
                                    this.push_pat_shadow_none(pat, "");
                                }
                            }
                        }
                    }
                }
            }
        }

        // Case 0: One branch needs an inference hint (e.g. `.sum()`, `.collect()`,
        // untyped int, or local `let v = expr?; ... v`) while another sibling branch
        // has a concrete inferrable type.
        let branch_tail_needs_hint =
            |this: &mut Self, stmt_lists: &[BranchEnv<'_>], tail: &Expr| -> bool {
                if expr_needs_inference_hint(tail) || this.expr_has_unbound_generic_ret(tail) {
                    return true;
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &tail.kind
                    && segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    let tname = &segs[0];
                    for &env in stmt_lists.iter().rev() {
                        let BranchEnv::Stmts(stmts) = env else {
                            continue;
                        };
                        for st in stmts.iter().rev() {
                            if let StmtKind::Let {
                                pat:
                                    Pat {
                                        kind:
                                            PatKind::Ident {
                                                name, subpat: None, ..
                                            },
                                        ..
                                    },
                                ty: None,
                                init: Some(ie),
                                ..
                            } = &st.kind
                                && name == tname
                            {
                                return expr_needs_inference_hint(ie)
                                    || this.expr_has_unbound_generic_ret(ie);
                            }
                        }
                    }
                }
                false
            };
        if seed_slots.is_empty()
            && live.iter().any(|(s, e)| branch_tail_needs_hint(self, s, e))
            && !matches!(live[0].1.kind, ExprKind::Tuple(_))
        {
            for (stmts, tail) in &live {
                if is_bare_none_path(tail)
                    || is_untyped_int_expr(tail)
                    || is_untyped_float_expr(tail)
                    || super::ast_util::expr_has_untyped_num_lit(tail)
                    || branch_tail_needs_hint(self, stmts, tail)
                {
                    continue;
                }
                let mark = self.hint_env.len();
                push_branch_lets(self, stmts);
                let cand = self.quick_infer_expr_ty(tail);
                self.hint_env.truncate(mark);
                if let Some(ct) = cand
                    && !self.sema.types.is_unsized(ct)
                    && !matches!(self.sema.types.get(ct), TypeKind::FnPtr(_))
                    && !self.sema.mono_type_origin.get(&ct).is_some_and(|(og, ma)| {
                        Some(*og) == self.sema.core_option_gid()
                            && matches!(
                                ma.first(),
                                Some(MonoArg::Type(it))
                                    if matches!(self.sema.types.get(*it), TypeKind::FnPtr(_))
                            )
                    })
                {
                    return Some(ct);
                }
            }
            // Combine `iter.collect()` in one branch with `Vec::new()` / `HashSet::new()` in a sibling.
            let mut container_gid: Option<GenericTypeId> = None;
            let mut collect_elem: Option<TypeId> = None;
            for (stmts, tail) in &live {
                if container_gid.is_none()
                    && let Some(gid) = self.extract_unannotated_ctor_gid(tail)
                    && matches!(
                        self.sema.generic_types[gid.0 as usize].name.as_str(),
                        "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "BinaryHeap"
                            | "IndexSet"
                            | "UnordSet"
                            | "BTreeMap"
                            | "HashMap"
                            | "IndexMap"
                    )
                {
                    container_gid = Some(gid);
                }
                if collect_elem.is_none()
                    && let ExprKind::MethodCall {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = &tail.kind
                    && method == "collect"
                    && ty_args.is_empty()
                    && args.is_empty()
                {
                    let mark = self.hint_env.len();
                    push_branch_lets(self, stmts);
                    collect_elem = self.infer_for_iter_elem_ty(receiver, false);
                    self.hint_env.truncate(mark);
                }
            }
            if let (Some(tgid), Some(et)) = (container_gid, collect_elem)
                && let Some(ct) = self.instantiate_collect_container(tgid, et, span)
            {
                return Some(ct);
            }
            if live.iter().any(|(_, e)| is_untyped_int_expr(e))
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                fn collect_into_recvs<'b>(e: &'b Expr, out: &mut Vec<&'b Expr>) {
                    match &e.kind {
                        ExprKind::Block { block, .. } => {
                            if let Some(t) = block.tail.as_deref() {
                                collect_into_recvs(t, out);
                            }
                        }
                        ExprKind::Match { arms, .. } => {
                            for a in arms {
                                collect_into_recvs(&a.body, out);
                            }
                        }
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        }
                        | ExprKind::IfLet {
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            if let Some(t) = then_blk.tail.as_deref() {
                                collect_into_recvs(t, out);
                            }
                            if let Some(ee) = else_expr.as_deref() {
                                collect_into_recvs(ee, out);
                            }
                        }
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } if method == "into" && ty_args.is_empty() && args.is_empty() => {
                            out.push(receiver);
                        }
                        _ => {}
                    }
                }
                let mut into_recvs = Vec::new();
                for (stmts, tail) in &live {
                    let mark = self.hint_env.len();
                    push_branch_lets(self, stmts);
                    into_recvs.clear();
                    collect_into_recvs(tail, &mut into_recvs);
                    for recv in &into_recvs {
                        if let Some(src_ty) = self.quick_infer_expr_ty(recv)
                            && !self.sema.types.is_int(src_ty)
                            && !self.sema.types.is_float(src_ty)
                        {
                            let mut uniq_int: Option<TypeId> = None;
                            let mut multi = false;
                            for int_ty in [
                                TY_I8, TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE, TY_U8, TY_U16,
                                TY_U32, TY_U64, TY_U128, TY_USIZE,
                            ] {
                                if self.sema.type_implements_trait_with_args(
                                    int_ty,
                                    from_tid,
                                    &[src_ty],
                                ) {
                                    if uniq_int.is_some() {
                                        multi = true;
                                        break;
                                    }
                                    uniq_int = Some(int_ty);
                                }
                            }
                            if !multi && let Some(int_ty) = uniq_int {
                                self.hint_env.truncate(mark);
                                return Some(int_ty);
                            }
                        }
                    }
                    self.hint_env.truncate(mark);
                }
            }
        }

        // Case 1: Sibling `Ok(v)` / `Err(e)` branches -> `Result<V, E>`.
        let mut ok_ty: Option<TypeId> = None;
        let mut err_ty: Option<TypeId> = None;
        let mut all_ok_or_err = true;
        for (stmts, tail) in &live {
            let ExprKind::Call { callee, args } = &tail.kind else {
                all_ok_or_err = false;
                break;
            };
            let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            else {
                all_ok_or_err = false;
                break;
            };
            if !parent_ty_args.is_empty() || !ty_args.is_empty() || args.len() != 1 {
                all_ok_or_err = false;
                break;
            }
            let mark = self.hint_env.len();
            push_branch_lets(self, stmts);
            match segs.last().map(String::as_str) {
                Some("Ok") => {
                    if ok_ty.is_none() {
                        ok_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                }
                Some("Err") => {
                    if err_ty.is_none() {
                        err_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                }
                _ => {
                    all_ok_or_err = false;
                }
            }
            self.hint_env.truncate(mark);
            if !all_ok_or_err {
                break;
            }
        }
        if all_ok_or_err
            && let (Some(ot), Some(et)) = (ok_ty, err_ty)
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                span,
            )
        {
            return Some(rty);
        }

        // Case 1b: Sibling 2-variant / 2-generic-param enum constructors
        // (e.g. `Either::Left(a)` / `Either::Right(b)` -> `Either<A, B>`, including
        // when bound to a local `let devices = Either::Left(...); (devices, len)`).
        fn resolve_branch_enum2_tail<'b>(envs: &[BranchEnv<'b>], e: &'b Expr) -> &'b Expr {
            if let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &e.kind
                && segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
            {
                let vname = &segs[0];
                for &env in envs.iter().rev() {
                    if let BranchEnv::Stmts(stmts) = env {
                        for st in stmts.iter().rev() {
                            if let StmtKind::Let {
                                pat:
                                    Pat {
                                        kind:
                                            PatKind::Ident {
                                                name, subpat: None, ..
                                            },
                                        ..
                                    },
                                init: Some(ie),
                                ..
                            } = &st.kind
                                && name == vname
                            {
                                return ie;
                            }
                        }
                    }
                }
            }
            e
        }
        let infer_enum2_across = |this: &mut BodyChecker<'_>,
                                  entries: &[(&[BranchEnv<'_>], &Expr)]|
         -> Option<TypeId> {
            let mut enum2_gid: Option<GenericTypeId> = None;
            let mut enum2_args: [Option<TypeId>; 2] = [None, None];
            for &(envs, raw_expr) in entries {
                let target = resolve_branch_enum2_tail(envs, raw_expr);
                let ExprKind::Call { callee, args } = &target.kind else {
                    return None;
                };
                let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                else {
                    return None;
                };
                if !parent_ty_args.is_empty() || !ty_args.is_empty() || args.len() != 1 {
                    return None;
                }
                let (egid, vidx) = this
                    .sema
                    .resolve_generic_enum_variant_path(segs, this.mod_id)?;
                if vidx >= 2 || this.sema.generic_types[egid.0 as usize].generics.len() != 2 {
                    return None;
                }
                if let Some(prev) = enum2_gid {
                    if prev != egid {
                        return None;
                    }
                } else {
                    enum2_gid = Some(egid);
                }
                if enum2_args[vidx].is_none() {
                    let mark = this.hint_env.len();
                    push_branch_lets(this, envs);
                    enum2_args[vidx] = this.quick_infer_expr_ty(&args[0]);
                    this.hint_env.truncate(mark);
                }
            }
            let (Some(egid), Some(t0), Some(t1)) = (enum2_gid, enum2_args[0], enum2_args[1]) else {
                return None;
            };
            let tpl = this.sema.generic_types[egid.0 as usize].clone();
            let GenericTypeKind::Enum(ref edecl) = tpl.kind else {
                return None;
            };
            let (Some(v0), Some(v1)) = (edecl.variants.first(), edecl.variants.get(1)) else {
                return None;
            };
            let (StructKind::Tuple(f0), StructKind::Tuple(f1)) = (&v0.kind, &v1.kind) else {
                return None;
            };
            if f0.len() != 1 || f1.len() != 1 {
                return None;
            }
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            this.sema.unify_type_expr(
                &f0[0].ty,
                t0,
                &tpl.generics,
                &mut inf_t,
                &mut inf_c,
                tpl.mod_id,
                None,
            );
            this.sema.unify_type_expr(
                &f1[0].ty,
                t1,
                &tpl.generics,
                &mut inf_t,
                &mut inf_c,
                tpl.mod_id,
                None,
            );
            let (_, margs) = this
                .finalize_generic_bindings(
                    &tpl.name,
                    &tpl.generics,
                    &inf_t,
                    &inf_c,
                    tpl.mod_id,
                    span,
                )
                .ok()?;
            this.sema
                .instantiate_generic_type_mono(egid, margs, span)
                .ok()
        };
        let live_refs: Vec<(&[BranchEnv<'_>], &Expr)> =
            live.iter().map(|(envs, t)| (envs.as_slice(), *t)).collect();
        if let Some(ety) = infer_enum2_across(self, &live_refs) {
            return Some(ety);
        }
        if let Some(Expr {
            kind: ExprKind::Tuple(first_es),
            ..
        }) = live.first().map(|(_, t)| *t)
            && first_es.len() >= 2
            && live
                .iter()
                .all(|(_, t)| matches!(&t.kind, ExprKind::Tuple(es) if es.len() == first_es.len()))
        {
            let arity = first_es.len();
            let mut tup_tys = Vec::with_capacity(arity);
            let mut any_enum2 = false;
            let mut all_ok = true;
            for slot in 0..arity {
                let slot_entries: Vec<(&[BranchEnv<'_>], &Expr)> = live
                    .iter()
                    .map(|(envs, t)| {
                        let ExprKind::Tuple(es) = &t.kind else {
                            unreachable!()
                        };
                        (envs.as_slice(), &es[slot])
                    })
                    .collect();
                if let Some(ety) = infer_enum2_across(self, &slot_entries) {
                    any_enum2 = true;
                    tup_tys.push(ety);
                } else {
                    let concrete = slot_entries.iter().find_map(|&(envs, se)| {
                        let mark = self.hint_env.len();
                        push_branch_lets(self, envs);
                        let t = self.quick_infer_expr_ty(se);
                        self.hint_env.truncate(mark);
                        t
                    });
                    if let Some(ct) = concrete {
                        tup_tys.push(ct);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok && any_enum2 {
                return Some(self.sema.types.intern_tuple(tup_tys));
            }
        }

        // Case 2: Sibling tuple branches `(a0, a1, ...)` with complementary slots
        // (including nested tuples like `(ty, (None, None, ...))` vs `(ty, (Some(a), Some(b), ...))`).
        fn infer_tuple_slots<'b>(
            this: &mut BodyChecker<'_>,
            branches: &[(Vec<BranchEnv<'b>>, &'b Expr)],
            seed_slots: &[Option<TypeId>],
            push_branch_lets: fn(&mut BodyChecker<'_>, &[BranchEnv<'_>]),
            depth: usize,
        ) -> Option<TypeId> {
            if depth > 4 {
                return None;
            }
            let arity = match &branches[0].1.kind {
                ExprKind::Tuple(es) if !es.is_empty() => es.len(),
                _ => return None,
            };
            if !branches
                .iter()
                .all(|(_, e)| matches!(&e.kind, ExprKind::Tuple(es) if es.len() == arity))
            {
                return None;
            }
            let mut slots: Vec<Option<TypeId>> = if seed_slots.len() == arity {
                seed_slots.to_vec()
            } else {
                vec![None; arity]
            };
            let mut any_needs_hint = false;
            for (stmts, tail) in branches {
                let ExprKind::Tuple(es) = &tail.kind else {
                    continue;
                };
                let mark = this.hint_env.len();
                push_branch_lets(this, stmts);
                for (j, e) in es.iter().enumerate() {
                    if is_bare_none_path(e) || expr_needs_inference_hint(e) {
                        any_needs_hint = true;
                    } else {
                        let is_generic_enum_ctor = match &e.kind {
                            ExprKind::Call { callee, .. } => matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                    if parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && this.sema.resolve_generic_enum_variant_path(segs, this.mod_id).is_some()
                            ),
                            ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } => {
                                parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && this
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, this.mod_id)
                                        .is_some()
                            }
                            ExprKind::StructLit { path, ty_args, .. } => {
                                ty_args.is_empty()
                                    && this
                                        .sema
                                        .resolve_generic_enum_variant_path(path, this.mod_id)
                                        .is_some()
                            }
                            _ => false,
                        };
                        if is_generic_enum_ctor && this.quick_infer_expr_ty(e).is_none() {
                            any_needs_hint = true;
                        }
                    }
                    if is_bare_none_path(e) {
                        continue;
                    }
                    if is_untyped_int_expr(e) || is_untyped_float_expr(e) {
                        if slots[j].is_some() {
                            any_needs_hint = true;
                        }
                        continue;
                    }
                    if !expr_needs_inference_hint(e)
                        && let Some(t) = this.quick_infer_expr_ty(e)
                        && !this.sema.types.is_unsized(t)
                    {
                        let keep_int_seed = matches!(slots[j], Some(st) if st != TY_I32 && this.sema.types.is_int(st))
                            && t == TY_I32
                            && matches!(&e.kind, ExprKind::Path { segs, .. } if segs.len() == 1);
                        let keep_vec_int_seed = slots[j]
                            .and_then(|st| this.sema.vec_elem_ty(st))
                            .is_some_and(|se| se != TY_I32 && this.sema.types.is_int(se))
                            && this.sema.vec_elem_ty(t) == Some(TY_I32);
                        let can_refine = slots[j].is_none()
                            || (slots[j] == Some(TY_I32)
                                && this.sema.types.is_int(t)
                                && t != TY_I32)
                            || (slots[j].and_then(|st| this.sema.vec_elem_ty(st)) == Some(TY_I32)
                                && this
                                    .sema
                                    .vec_elem_ty(t)
                                    .is_some_and(|et| et != TY_I32 && this.sema.types.is_int(et)));
                        if keep_int_seed || keep_vec_int_seed {
                            any_needs_hint = true;
                        } else if can_refine {
                            slots[j] = Some(t);
                        }
                    } else if slots[j].is_some()
                        && matches!(&e.kind, ExprKind::Path { segs, .. } if segs.len() == 1)
                    {
                        any_needs_hint = true;
                    } else if slots[j].is_none()
                        && let ExprKind::Call { callee, args } = &e.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(inner_t) = this.quick_infer_expr_ty(&args[0])
                        && let Some(opt_gid) = this.sema.core_option_gid()
                        && let Ok(opt_t) = this.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_t)],
                            e.span,
                        )
                    {
                        slots[j] = Some(opt_t);
                    }
                }
                this.hint_env.truncate(mark);
            }
            for (j, slot) in slots.iter_mut().enumerate() {
                if slot.is_some() {
                    continue;
                }
                let sub_branches: Vec<(Vec<BranchEnv<'b>>, &'b Expr)> = branches
                    .iter()
                    .filter_map(|(stmts, e)| match &e.kind {
                        ExprKind::Tuple(es) => Some((stmts.clone(), &es[j])),
                        _ => None,
                    })
                    .collect();
                if sub_branches.len() == branches.len()
                    && matches!(sub_branches[0].1.kind, ExprKind::Tuple(_))
                    && let Some(sub_ty) =
                        infer_tuple_slots(this, &sub_branches, &[], push_branch_lets, depth + 1)
                {
                    *slot = Some(sub_ty);
                    any_needs_hint = true;
                }
            }
            if any_needs_hint && slots.iter().any(Option::is_some) {
                for (j, slot) in slots.iter_mut().enumerate() {
                    if slot.is_some() {
                        continue;
                    }
                    let all_int = branches.iter().all(
                        |(_, e)| matches!(&e.kind, ExprKind::Tuple(es) if is_untyped_int_expr(&es[j])),
                    );
                    let all_flt = branches.iter().all(|(_, e)| {
                        matches!(&e.kind, ExprKind::Tuple(es) if is_untyped_float_expr(&es[j]))
                    });
                    if all_int {
                        *slot = Some(TY_I32);
                    } else if all_flt {
                        *slot = Some(TY_F64);
                    }
                }
            }
            if any_needs_hint && slots.iter().all(Option::is_some) {
                let concrete: Vec<TypeId> = slots.into_iter().flatten().collect();
                return Some(this.sema.types.intern_tuple(concrete));
            }
            None
        }
        if let Some(tup_ty) = infer_tuple_slots(self, &live, seed_slots, push_branch_lets, 0) {
            return Some(tup_ty);
        }
        // Case 3: `Some((...))` / `None` branches with complementary tuple slots.
        if let Some(opt_gid) = self.sema.core_option_gid() {
            let mut some_branches: Vec<(Vec<BranchEnv<'_>>, &Expr)> = Vec::new();
            let mut all_opt = true;
            for (envs, tail) in &live {
                if is_bare_none_path(tail) {
                    continue;
                }
                if let ExprKind::Call { callee, args } = &tail.kind
                    && args.len() == 1
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("Some")
                    && matches!(args[0].kind, ExprKind::Tuple(_))
                {
                    some_branches.push((envs.clone(), &args[0]));
                } else {
                    all_opt = false;
                    break;
                }
            }
            if all_opt
                && some_branches.len() >= 2
                && let Some(inner_tup) =
                    infer_tuple_slots(self, &some_branches, &[], push_branch_lets, 0)
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(inner_tup)],
                    span,
                )
            {
                return Some(opt_ty);
            }
        }
        None
    }

    pub(super) fn infer_common_array_elem_ty(
        &mut self,
        elems: &[&Expr],
        span: Span,
        default_nums: bool,
    ) -> Option<TypeId> {
        if elems.is_empty() {
            return None;
        }
        // Per-slot tuple inference across all array elements, e.g.
        // `[(0, 4, u32::MAX, true), (0, usize::MAX, 1, false)]` or
        // `[("off", Ok(Level::Off)), ("bad", Err(ParseErr))]`.
        if let ExprKind::Tuple(first_ts) = &elems[0].kind
            && !first_ts.is_empty()
            && elems
                .iter()
                .all(|e| matches!(&e.kind, ExprKind::Tuple(ts) if ts.len() == first_ts.len()))
        {
            let arity = first_ts.len();
            let mut slot_tys = Vec::with_capacity(arity);
            let mut any_inferred = false;
            for i in 0..arity {
                let col: Vec<&Expr> = elems
                    .iter()
                    .map(|e| match &e.kind {
                        ExprKind::Tuple(ts) => &ts[i],
                        _ => unreachable!(),
                    })
                    .collect();
                if let Some(t) = self.infer_common_array_elem_ty(&col, span, default_nums) {
                    slot_tys.push(t);
                    any_inferred = true;
                } else if default_nums && col.iter().all(|e| is_untyped_int_expr(e)) {
                    slot_tys.push(TY_I32);
                } else if default_nums && col.iter().all(|e| is_untyped_float_expr(e)) {
                    slot_tys.push(TY_F64);
                } else {
                    return None;
                }
            }
            if any_inferred {
                return Some(self.sema.types.intern_tuple(slot_tys));
            }
        }
        // Cross-element generic enum inference: `Ok(a)`/`Err(b)`, `Some(a)`/`None`,
        // `Left(a)`/`Right(b)`.
        let mut ok_ty: Option<TypeId> = None;
        let mut err_ty: Option<TypeId> = None;
        let mut some_ty: Option<TypeId> = None;
        let mut left_ty: Option<TypeId> = None;
        let mut right_ty: Option<TypeId> = None;
        let mut either_gid: Option<GenericTypeId> = None;
        for &e in elems {
            if let ExprKind::Call { callee, args } = &e.kind
                && args.len() == 1
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
            {
                match segs.last().map(String::as_str) {
                    Some("Ok") if ok_ty.is_none() => {
                        ok_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                    Some("Err") if err_ty.is_none() => {
                        err_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                    Some("Some") if some_ty.is_none() => {
                        some_ty = self.quick_infer_expr_ty(&args[0]);
                    }
                    Some("Left") if left_ty.is_none() => {
                        left_ty = self.quick_infer_expr_ty(&args[0]);
                        if either_gid.is_none() {
                            either_gid = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .map(|(g, _)| g);
                        }
                    }
                    Some("Right") if right_ty.is_none() => {
                        right_ty = self.quick_infer_expr_ty(&args[0]);
                        if either_gid.is_none() {
                            either_gid = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .map(|(g, _)| g);
                        }
                    }
                    _ => {}
                }
            }
        }
        if let (Some(ot), Some(et)) = (ok_ty, err_ty)
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                span,
            )
        {
            return Some(rt);
        }
        if let Some(st) = some_ty
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(st)], span)
        {
            return Some(ot);
        }
        if let (Some(lt), Some(rt), Some(egid)) = (left_ty, right_ty, either_gid)
            && let Ok(et) = self.sema.instantiate_generic_type_mono(
                egid,
                vec![MonoArg::Type(lt), MonoArg::Type(rt)],
                span,
            )
        {
            return Some(et);
        }
        let is_range_slice_ref = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } if matches!(
                    &inner.kind,
                    ExprKind::Index { index, .. } if matches!(index.kind, ExprKind::Range { .. })
                )
            )
        };
        let mut first_ty: Option<TypeId> = None;
        for &e in elems {
            if !is_untyped_num_lit(e)
                && let Some(t) = self.quick_infer_expr_ty(e)
            {
                if let Some(prev) = first_ty {
                    if prev != t
                        && let TypeKind::Ref {
                            mutable: m1,
                            inner: i1,
                        } = *self.sema.types.get(prev)
                        && let TypeKind::Ref {
                            mutable: m2,
                            inner: i2,
                        } = *self.sema.types.get(t)
                    {
                        let e1 = match self.sema.types.get(i1) {
                            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                            _ => None,
                        };
                        let e2 = match self.sema.types.get(i2) {
                            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                            _ => None,
                        };
                        if let (Some(a), Some(b)) = (e1, e2)
                            && a == b
                        {
                            let sl = self.sema.types.intern_slice(a);
                            first_ty = Some(self.sema.types.intern_ref(m1 && m2, sl));
                        }
                    }
                } else {
                    first_ty = Some(t);
                }
            }
        }
        if let Some(t) = first_ty {
            if let TypeKind::Ref { mutable, inner } = *self.sema.types.get(t)
                && let TypeKind::Array { elem, .. } = *self.sema.types.get(inner)
                && elems.iter().any(|e| is_range_slice_ref(e))
            {
                let sl = self.sema.types.intern_slice(elem);
                return Some(self.sema.types.intern_ref(mutable, sl));
            }
            return Some(t);
        }
        if default_nums {
            for &e in elems {
                if !is_untyped_num_lit(e)
                    && let Some(t) = self.quick_infer_expr_ty_ex(e, true)
                {
                    return Some(t);
                }
            }
        }
        None
    }
}

fn expr_needs_raw_ptr_hint(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::MethodCall {
            method,
            ty_args,
            args,
            ..
        } if ty_args.is_empty() => {
            if matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr") && args.is_empty() {
                return true;
            }
            if matches!(
                method.as_str(),
                "map_or" | "map_or_else" | "unwrap_or" | "unwrap_or_else"
            ) {
                return args.iter().any(|a| match &a.kind {
                    ExprKind::Closure { body, .. } => expr_needs_raw_ptr_hint(body),
                    _ => expr_needs_raw_ptr_hint(a),
                });
            }
            false
        }
        ExprKind::Call { callee, args } if args.len() == 1 => matches!(
            &callee.kind,
            ExprKind::QualifiedPath { item, ty_args, .. }
                if ty_args.is_empty() && item == "cast"
        ),
        ExprKind::Cast { ty, .. } => type_expr_has_infer(ty),
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(expr_needs_raw_ptr_hint),
        _ => false,
    }
}
