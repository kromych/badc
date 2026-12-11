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
    is_untyped_int_expr, is_untyped_num_lit, pat_binds_any_var, type_expr_has_infer,
    unify_branch_types,
};
use super::{BodyChecker, LoopCtx};

impl<'a> BodyChecker<'a> {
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
            ExprKind::FloatLit { value, suffix } => {
                let ty = match suffix {
                    Some(FloatSuffix::F32) => TY_F32,
                    Some(FloatSuffix::F64) => TY_F64,
                    None => expected
                        .filter(|&t| self.sema.types.is_float(t))
                        .unwrap_or(TY_F64),
                };
                Ok(HirExpr {
                    kind: HirExprKind::FloatLit(*value),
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
                item,
                ty_args,
                ..
            } => self.check_qualified_path_expr(qself, trait_path.as_deref(), item, ty_args, span),
            ExprKind::ConstBlock(block) => {
                let cexpr = Expr {
                    kind: ExprKind::ConstBlock(block.clone()),
                    span,
                };
                let (cv, cty) =
                    self.sema
                        .eval_const_expr(&cexpr, expected, self.mod_id, self.self_ty)?;
                Ok(self.const_val_to_hir(&cv, cty, span))
            }
            ExprKind::Block {
                label,
                is_unsafe: _,
                block,
            } => {
                if let Some(lbl) = label {
                    let lid = self.sema.fresh_label_id();
                    self.loops.push(LoopCtx {
                        label: Some(lbl.clone()),
                        label_id: lid,
                        is_block: true,
                        break_ty: expected,
                    });
                    let hb = self.check_block(block, expected)?;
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
                let hc = self.check_expr(cond, Some(TY_BOOL));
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
                let then_has_bare_none = then_blk
                    .tail
                    .as_deref()
                    .is_some_and(expr_contains_bare_none);
                if expected.is_none()
                    && !expr_contains_let(cond)
                    && let Some(ee) = else_expr
                    && then_blk.tail.as_deref().is_some_and(|t| {
                        expr_needs_inference_hint(t) || self.expr_has_unbound_generic_ret(t)
                    })
                    && !(is_untyped_int_expr(ee)
                        || is_untyped_float_expr(ee)
                        || is_bare_none_path(ee)
                        || expr_first_branch_has_bare_none(ee)
                        || (expr_needs_inference_hint(ee)
                            && !matches!(&ee.kind, ExprKind::Path { .. })
                            && !then_has_bare_none)
                        || self.expr_has_unbound_generic_ret(ee))
                {
                    self.pop_scope();
                    let he = self.check_expr(ee, None)?;
                    self.push_scope();
                    let ht_res = self.check_block(then_blk, Some(he.ty));
                    self.pop_scope();
                    let ht = ht_res?;
                    let ty = unify_branch_types(ht.ty, he.ty);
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
                let then_exp =
                    expected.or_else(|| {
                        if then_blk.tail.as_deref().is_some_and(|t| {
                            expr_needs_inference_hint(t) || expr_is_closure_like(t)
                        }) {
                            else_expr
                                .as_deref()
                                .and_then(|ee| self.quick_infer_expr_ty(ee))
                        } else {
                            None
                        }
                    });
                let ht_res = self.check_block(then_blk, then_exp);
                self.pop_scope();
                let ht = ht_res?;
                if let Some(ee) = else_expr {
                    let prefer_expected =
                        expected.is_some_and(|exp| self.is_coercive_branch_expected(exp));
                    let exp_else = if prefer_expected {
                        expected
                    } else if ht.ty != TY_NEVER {
                        Some(ht.ty)
                    } else {
                        expected
                    };
                    let he = self.check_expr(ee, exp_else)?;
                    let ty = if prefer_expected
                        && ht.ty != he.ty
                        && ht.ty != TY_NEVER
                        && he.ty != TY_NEVER
                    {
                        expected.unwrap()
                    } else {
                        unify_branch_types(ht.ty, he.ty)
                    };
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
            ExprKind::Let { pat, scrutinee } => {
                let hs = self.check_expr(scrutinee, None)?;
                let sty = hs.ty;
                if sty == TY_NEVER {
                    return Ok(hs);
                }
                let hpat = self.check_pat(pat, sty)?;
                Ok(HirExpr {
                    kind: HirExprKind::Match {
                        scrutinee: Box::new(hs),
                        arms: vec![
                            HirMatchArm {
                                pat: hpat,
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::BoolLit(true),
                                    ty: TY_BOOL,
                                    span,
                                },
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::Wildcard,
                                    ty: sty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::BoolLit(false),
                                    ty: TY_BOOL,
                                    span,
                                },
                                span,
                            },
                        ],
                    },
                    ty: TY_BOOL,
                    span,
                })
            }
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, then_blk);
                let hs = self.check_expr(scrutinee, scrut_exp)?;
                let hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
                let sty = hs.ty;
                self.push_scope();
                let hpat = self.check_pat(pat, sty)?;
                let ht = self.check_block_inner(then_blk, expected)?;
                self.pop_scope();
                let (else_body, ty) = if let Some(ee) = else_expr {
                    let prefer_expected =
                        expected.is_some_and(|exp| self.is_coercive_branch_expected(exp));
                    let exp_else = if prefer_expected {
                        expected
                    } else if ht.ty != TY_NEVER {
                        Some(ht.ty)
                    } else {
                        expected
                    };
                    let he = self.check_expr(ee, exp_else)?;
                    let ty = if prefer_expected
                        && ht.ty != he.ty
                        && ht.ty != TY_NEVER
                        && he.ty != TY_NEVER
                    {
                        expected.unwrap()
                    } else {
                        unify_branch_types(ht.ty, he.ty)
                    };
                    (self.coerce_expr(he, ty)?, ty)
                } else {
                    (
                        HirExpr {
                            kind: HirExprKind::Unit,
                            ty: TY_UNIT,
                            span,
                        },
                        TY_UNIT,
                    )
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
                    },
                    ty,
                    span,
                })
            }
            ExprKind::Match { scrutinee, arms } => {
                // Propagate `expected` into `match e { Ok(v) => v / Some(v), ... }`.
                let mut scrut_exp: Option<TypeId> = None;
                if let Some(exp_ty) = expected
                    && let Some(ok_ty) = arms.iter().find_map(|a| {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && path.last().map(String::as_str) == Some("Ok")
                            && elems.len() == 1
                            && let PatKind::Ident { name, .. } = &elems[0].kind
                        {
                            self.unwrap_var_use(&a.body, name, exp_ty)
                        } else {
                            None
                        }
                    })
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
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_hint)],
                        span,
                    ) {
                        scrut_exp = Some(rt);
                    }
                }
                if scrut_exp.is_none() {
                    for a in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &a.pat.kind
                            && elems.len() == 1
                        {
                            let outer = path.last().map(String::as_str);
                            let inner_ty = match &elems[0].kind {
                                PatKind::TupleStruct { path: ip, .. }
                                | PatKind::Struct { path: ip, .. }
                                | PatKind::Path(ip) => self
                                    .sema
                                    .resolve_enum_variant_path(ip, self.mod_id, self.self_ty)
                                    .map(|(et, _)| et)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(ip, self.mod_id, self.self_ty)
                                    }),
                                _ => None,
                            };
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
                if scrut_exp.is_none()
                    && let Some(exp) = expected
                    && arms.len() == 2
                    && arms.iter().any(|a| {
                        matches!(
                            &a.pat.kind,
                            PatKind::TupleStruct { path, elems, .. }
                                if path.last().map(String::as_str) == Some("Ok")
                                    && elems.len() == 1
                        )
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
                        self.hint_env.push((String::from(n1), h1.ty));
                        let h0_exp = self.scan_expr_for_var_hint(n0, arm_body);
                        self.hint_env.truncate(mark);
                        let h0 = self.check_expr(&es[0], h0_exp)?;
                        (h0, h1)
                    } else {
                        let h0 = self.check_expr(&es[0], None)?;
                        let h1_exp = if e1_need {
                            let mark = self.hint_env.len();
                            self.hint_env.push((String::from(n0), h0.ty));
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
                    self.check_expr(scrutinee, scrut_exp)?
                };
                let hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
                let sty = hs.ty;
                let mut hir_arms = Vec::with_capacity(arms.len());
                let mut res_ty: Option<TypeId> = expected.or_else(|| {
                    arms.iter().find_map(|a| {
                        (!is_untyped_int_expr(&a.body) && !pat_binds_any_var(&a.pat))
                            .then(|| self.quick_infer_expr_ty(&a.body))
                            .flatten()
                    })
                });
                // In `-> Result<impl Trait, Error>` functions, infer `Ok(v)` arm type
                // before checking an earlier `None => Err(...)` arm.
                if res_ty.is_none()
                    && let Some((pr_mod, pr)) = self.partial_rpit_ret.clone()
                    && let TypeExprKind::Path { segs, args } = &pr.kind
                    && segs.last().map(String::as_str) == Some("Result")
                    && args.len() == 2
                    && let GenericArg::Type(err_te) = &args[1]
                    && !type_expr_has_infer(err_te)
                    && let Ok(err_ty) = self.sema.resolve_type(err_te, pr_mod, self.self_ty)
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
                fn is_deferred_arm(body: &Expr) -> bool {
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
                        ExprKind::Tuple(es) => es.iter().any(is_deferred_arm),
                        ExprKind::Block { block, .. } => {
                            block.tail.as_deref().is_some_and(is_deferred_arm)
                        }
                        _ => false,
                    }
                }
                let mut arm_order: Vec<usize> = (0..arms.len()).collect();
                if res_ty.is_none() {
                    let deferred: Vec<bool> = arms
                        .iter()
                        .map(|a| {
                            is_deferred_arm(&a.body) || self.expr_has_unbound_generic_ret(&a.body)
                        })
                        .collect();
                    if deferred.iter().any(|&d| d) {
                        arm_order.sort_by_key(|&i| if deferred[i] { 1u8 } else { 0u8 });
                    }
                }
                let mut hir_arms_slots: Vec<Option<HirMatchArm>> = vec![None; arms.len()];
                for arm_idx in arm_order {
                    let arm = &arms[arm_idx];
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
                    let hbody = self.check_expr(&arm.body, res_ty)?;
                    self.pop_scope();
                    if res_ty.is_none() && hbody.ty != TY_NEVER {
                        res_ty = Some(hbody.ty);
                    }
                    hir_arms_slots[arm_idx] = Some(HirMatchArm {
                        pat: hpat,
                        guard: hguard,
                        body: hbody,
                        span: arm.span,
                    });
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

                let final_ty = res_ty.unwrap_or(TY_NEVER);
                let mut coerced_arms = Vec::with_capacity(hir_arms.len());
                for mut arm in hir_arms {
                    arm.body = self.coerce_expr(arm.body, final_ty)?;
                    coerced_arms.push(arm);
                }
                Ok(HirExpr {
                    kind: HirExprKind::Match {
                        scrutinee: Box::new(hs),
                        arms: coerced_arms,
                    },
                    ty: final_ty,
                    span,
                })
            }
            ExprKind::Loop { label, body } => {
                let lid = self.sema.fresh_label_id();
                self.loops.push(LoopCtx {
                    label: label.clone(),
                    label_id: lid,
                    is_block: false,
                    break_ty: expected,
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
                let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, body);
                let hs = self.check_expr(scrutinee, scrut_exp)?;
                let hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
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
                if self.is_inferring_ret {
                    let prev_hint = self.expected_closure_sig.clone();
                    if let Some(ref rpit) = self.rpit_sig {
                        self.expected_closure_sig = Some((rpit.params.clone(), Some(rpit.ret)));
                    }
                    let hv = match value {
                        Some(v) => {
                            let exp = self.inferred_ret;
                            let e = self.check_expr(v, exp)?;
                            let target = match self.inferred_ret {
                                Some(t) => t,
                                None => {
                                    self.inferred_ret = Some(e.ty);
                                    e.ty
                                }
                            };
                            Some(Box::new(self.coerce_expr(e, target)?))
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
                let ret_ty = self.ret_ty;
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
                    let hi = self.check_expr(inner, expected)?;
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
                    let hi = self.check_expr(inner, expected)?;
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
                    let hi = self.check_expr(inner, None)?;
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
                        && ib.fields.len() >= 2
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
                                field_idx: 1,
                                offset: ib.fields[1].offset,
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
                UnaryOp::AddrOf | UnaryOp::AddrOfMut => {
                    let mutable = *op == UnaryOp::AddrOfMut;
                    // Handle promoted `&const { ... }` inline const blocks directly.
                    if !mutable && matches!(inner.kind, ExprKind::ConstBlock(_)) {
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
                        let hsub = self.check_expr(sub, None)?;
                        if self.sema.is_string_ty(hsub.ty) && !mutable {
                            let sref = self.make_string_str_expr(hsub, span);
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
                                span,
                            );
                        }
                        if !is_untyped_int_expr(index) {
                            let hi = self.check_expr(index, None)?;
                            if let Some(sliced) =
                                self.try_check_slice_by_range_val(base, &hi, mutable, span)?
                            {
                                return if let Some(exp) = expected {
                                    self.coerce_expr(sliced, exp)
                                } else {
                                    Ok(sliced)
                                };
                            }
                        }
                    }
                    let exp_inner = expected.and_then(|t| self.sema.types.deref_inner(t));
                    let hi = self.check_expr(inner, exp_inner)?;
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
                let hl = self.check_mut_place_expr(lhs)?;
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
                let rhs_is_ref = matches!(
                    rhs.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        ..
                    }
                );
                let r_exp = if matches!(op, BinOpKind::Shl | BinOpKind::Shr)
                    || (!self.sema.types.is_numeric(hl.ty) && hl.ty != TY_BOOL)
                {
                    None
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
                let pre_target = if !type_expr_has_infer(ty) {
                    self.sema.resolve_type(ty, self.mod_id, self.self_ty).ok()
                } else {
                    None
                };
                let inner_hint = pre_target.filter(|&t| {
                    self.sema
                        .types
                        .deref_inner(t)
                        .is_some_and(|di| matches!(self.sema.types.get(di), TypeKind::DynTrait(dt) if dt.fn_sig.is_some()))
                        && expr_is_closure_like(inner)
                });
                let hi = self.check_expr(inner, inner_hint)?;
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
                // `Box<Concrete>` as `Box<dyn Trait>`, `Box<[T; N]>` as `Box<[T]>`, `Box<dyn Sub>` as `Box<dyn Super>`.
                if let (Some(si), Some(ti)) = (
                    self.sema.box_inner_ty(hi.ty),
                    self.sema.box_inner_ty(target),
                ) && let Some(coerced) = self.try_coerce_box(hi.clone(), si, target, ti, span)?
                {
                    return Ok(coerced);
                }
                // Thin ref/ptr `&T` / `&mut T` / `*const T` / `*mut T` as `&dyn Trait` / `*const dyn Trait`.
                if let (Some(si), Some(ti)) = (
                    self.sema.types.deref_inner(hi.ty),
                    self.sema.types.deref_inner(target),
                ) && !self.sema.types.is_unsized(si)
                    && matches!(self.sema.types.get(ti), TypeKind::DynTrait(_))
                {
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
                        span,
                    );
                }
                let hb = self.check_expr(base, None)?;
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
                        let he = self.check_expr(e, et)?;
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
                let mut exp_elem = expected.and_then(|t| match self.sema.types.get(t) {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                    _ => None,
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
                if exp_elem.is_none() && is_untyped_num_lit(&elems[0]) {
                    for e in &elems[1..] {
                        if !is_untyped_num_lit(e)
                            && let Some(t) = self.quick_infer_expr_ty(e)
                        {
                            exp_elem = Some(t);
                            break;
                        }
                    }
                }
                let first = self.check_expr(&elems[0], exp_elem)?;
                let ety = exp_elem.unwrap_or(first.ty);
                let mut out = vec![self.coerce_expr(first, ety)?];
                for e in &elems[1..] {
                    let he = self.check_expr(e, Some(ety))?;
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
                let exp_elem = expected.and_then(|t| match self.sema.types.get(t) {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                    _ => None,
                });
                let hv = self.check_expr(value, exp_elem)?;
                let (cnt_v, _) =
                    self.sema
                        .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)?;
                let len = cnt_v.as_i128().ok_or_else(|| {
                    RustError::new(
                        Phase::Sema,
                        count.span,
                        "array repeat count must be constant integer",
                    )
                })?;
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
            ExprKind::FormatPrint {
                stderr,
                newline,
                fmt,
                args,
            } => {
                let mut hargs = Vec::with_capacity(args.len());
                for a in args {
                    hargs.push(self.check_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::FormatPrint {
                        stderr: *stderr,
                        newline: *newline,
                        fmt: fmt.clone(),
                        args: hargs,
                    },
                    ty: TY_UNIT,
                    span,
                })
            }
            ExprKind::FormatWrite {
                target,
                newline,
                fmt,
                args,
            } => self.check_format_write(target, *newline, fmt, args, span),
            ExprKind::Try(inner) => self.check_try_expr(inner, expected, span),
            ExprKind::Panic { fmt, args } => {
                let mut hargs = Vec::with_capacity(args.len());
                for a in args {
                    hargs.push(self.check_expr(a, None)?);
                }
                Ok(HirExpr {
                    kind: HirExprKind::Panic {
                        fmt: fmt.clone(),
                        args: hargs,
                    },
                    ty: TY_NEVER,
                    span,
                })
            }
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
                let lhs_needs = lhs_untyped
                    || (expr_needs_inference_hint(lhs)
                        && (!matches!(&lhs.kind, ExprKind::Path { .. }) || is_bare_none_path(lhs)));
                let rhs_needs = rhs_untyped
                    || (expr_needs_inference_hint(rhs)
                        && (!matches!(&rhs.kind, ExprKind::Path { .. }) || is_bare_none_path(rhs)));
                let check_rhs_first = (is_bare_none_path(lhs) && !is_bare_none_path(rhs))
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
                let (hl, hr) = if check_rhs_first {
                    let hr = self.check_expr(rhs, None)?;
                    let lhint = if lhs_needs {
                        Some(strip_mut_hint(self, hr.ty, lhs))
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
                    let lhs_hint = if expr_needs_inference_hint(lhs) && !rhs_needs {
                        self.quick_infer_expr_ty(rhs)
                            .map(|t| strip_mut_hint(self, t, lhs))
                    } else {
                        None
                    };
                    let hl = match lhs_hint {
                        Some(h) => self
                            .check_expr(lhs, Some(h))
                            .or_else(|_| self.check_expr(lhs, None))?,
                        None => self.check_expr(lhs, None)?,
                    };
                    let rhint = if rhs_needs {
                        Some(strip_mut_hint(self, hl.ty, rhs))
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
        let mut hb = if let (Some(exp), FieldName::Index(tidx), ExprKind::Tuple(elems)) =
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
        } else {
            self.check_expr(base, None)?
        };
        // Check `.await` before erroring when no field named `await` exists on the value.
        if let FieldName::Named(ref fnm) = *field
            && fnm == "await"
        {
            let has_await_field = match self.sema.types.get(hb.ty) {
                TypeKind::Struct(st) => st.fields.iter().any(|f| f.name == "await"),
                TypeKind::Union(ut) => ut.fields.iter().any(|f| f.name == "await"),
                _ => false,
            };
            if !has_await_field
                && let Some(cm) = self.sema.core_mod_id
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
                        consts: BTreeMap::new(),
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
                    span: base.span,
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
                        span: base.span,
                    };
                    hb = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: box_in,
                        span: base.span,
                    };
                    continue;
                }
                if let Some(rc_in) = self.sema.rc_inner_ty(hb.ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(hb.ty).clone()
                    && let Some(rc_ptr_f) = st.fields.first()
                    && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                    && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                    && ib.fields.len() >= 2
                {
                    let ptr_expr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(hb),
                            field_idx: 0,
                            offset: 0,
                            is_packed: false,
                        },
                        ty: rc_ptr_f.ty,
                        span: base.span,
                    };
                    let deref_box = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: inner_box_ty,
                        span: base.span,
                    };
                    hb = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(deref_box),
                            field_idx: 1,
                            offset: ib.fields[1].offset,
                            is_packed: false,
                        },
                        ty: rc_in,
                        span: base.span,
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
                        span: base.span,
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
                    if deref_steps < 4
                        && let Some((dref_call, target_ty)) =
                            self.try_call_deref_trait(hb.clone(), false, base.span)?
                        && !self.sema.types.is_unsized(target_ty)
                    {
                        deref_steps += 1;
                        hb = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span: base.span,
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
                    if deref_steps < 4
                        && let Some((dref_call, target_ty)) =
                            self.try_call_deref_trait(hb.clone(), false, base.span)?
                        && !self.sema.types.is_unsized(target_ty)
                    {
                        deref_steps += 1;
                        hb = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(dref_call),
                            },
                            ty: target_ty,
                            span: base.span,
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
                let (hs, he, ity) =
                    if exp_idx.is_none() && is_untyped_num_lit(s) && !is_untyped_num_lit(e) {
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
}
