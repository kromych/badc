//! Core expression checking, literal/aggregate lowering, and dispatch to domain submodules.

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

mod control;
mod fields;
mod match_arms;
mod match_expr;
mod ops_cast;

impl<'a> BodyChecker<'a> {
    pub(in crate::rust::sema) fn unify_ref_deref_branch(
        &mut self,
        t1: TypeId,
        t2: TypeId,
    ) -> Option<TypeId> {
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
        // Solve nested generic call / method / tuple / closure / RPIT trait obligations
        // via HM `InferCx` once at the root of a combinator expression tree.
        let rpit_constraint = if self.rpit_ret_active {
            self.rpit_ret_te.clone()
        } else {
            None
        };
        let is_combinator_root = match &expr.kind {
            ExprKind::Call { callee, args } => {
                !args.is_empty()
                    && (args.iter().any(|a| {
                        matches!(
                            a.kind,
                            ExprKind::Call { .. }
                                | ExprKind::Tuple(_)
                                | ExprKind::Array(_)
                                | ExprKind::Closure { .. }
                                | ExprKind::MethodCall(_)
                                | ExprKind::Path { .. }
                        )
                    }) || matches!(
                        callee.kind,
                        ExprKind::Call { .. } | ExprKind::MethodCall(_) | ExprKind::Closure { .. }
                    ))
            }
            ExprKind::MethodCall(mc) => matches!(
                mc.receiver.kind,
                ExprKind::Call { .. }
                    | ExprKind::MethodCall(_)
                    | ExprKind::Try(_)
                    | ExprKind::Tuple(_)
                    | ExprKind::Array(_)
                    | ExprKind::ArrayRepeat { .. }
                    | ExprKind::Range { .. }
                    | ExprKind::Closure { .. }
                    | ExprKind::Path { .. }
                    | ExprKind::CharLit(_)
                    | ExprKind::StrLit(_)
                    | ExprKind::ByteStrLit(_)
            ),
            ExprKind::Try(inner) => matches!(
                inner.kind,
                ExprKind::Call { .. } | ExprKind::MethodCall(_) | ExprKind::Try(_)
            ),
            ExprKind::AssertEq(ae) => {
                matches!(
                    ae.lhs.kind,
                    ExprKind::Call { .. }
                        | ExprKind::MethodCall(_)
                        | ExprKind::Array(_)
                        | ExprKind::ArrayRepeat { .. }
                        | ExprKind::Unary { .. }
                        | ExprKind::Block { .. }
                        | ExprKind::Tuple(_)
                ) || matches!(
                    ae.rhs.kind,
                    ExprKind::Call { .. }
                        | ExprKind::MethodCall(_)
                        | ExprKind::Array(_)
                        | ExprKind::ArrayRepeat { .. }
                        | ExprKind::Unary { .. }
                        | ExprKind::Block { .. }
                        | ExprKind::Tuple(_)
                )
            }
            ExprKind::If {
                then_blk,
                else_expr: Some(_),
                ..
            } => {
                rpit_constraint.is_some()
                    && then_blk.tail.as_deref().is_some_and(|t| {
                        matches!(t.kind, ExprKind::Call { .. } | ExprKind::MethodCall(_))
                    })
            }
            _ => false,
        };
        let has_chained_fn_call = {
            let mut cur = expr;
            let mut found = false;
            for _ in 0..8 {
                match &cur.kind {
                    ExprKind::Call { callee, .. } => {
                        if matches!(
                            callee.kind,
                            ExprKind::Call { .. } | ExprKind::MethodCall(_) | ExprKind::Try(_)
                        ) {
                            found = true;
                            break;
                        }
                        break;
                    }
                    ExprKind::MethodCall(mc) => cur = &mc.receiver,
                    ExprKind::Try(inner) => cur = inner,
                    _ => break,
                }
            }
            found
        };
        let has_untyped_num_arg = {
            fn is_compound_with_untyped_num(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Array(_) | ExprKind::ArrayRepeat { .. } => {
                        super::ast_util::expr_has_untyped_num_lit(e)
                    }
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => is_compound_with_untyped_num(inner),
                    _ => false,
                }
            }
            match &expr.kind {
                ExprKind::Call { args, .. } => {
                    args.iter().any(is_compound_with_untyped_num)
                        || (args
                            .iter()
                            .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                            && args.iter().any(super::ast_util::expr_has_untyped_num_lit))
                }
                ExprKind::MethodCall(mc) => {
                    mc.args.iter().any(is_compound_with_untyped_num)
                        || (mc
                            .args
                            .iter()
                            .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                            && mc
                                .args
                                .iter()
                                .any(super::ast_util::expr_has_untyped_num_lit))
                        || {
                            let mut cur = expr;
                            let mut has_closure = false;
                            while let ExprKind::MethodCall(inner_mc) = &cur.kind {
                                if inner_mc
                                    .args
                                    .iter()
                                    .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                                {
                                    has_closure = true;
                                }
                                cur = &inner_mc.receiver;
                            }
                            has_closure
                                && matches!(
                                    cur.kind,
                                    ExprKind::Range { .. }
                                        | ExprKind::Array(_)
                                        | ExprKind::ArrayRepeat { .. }
                                        | ExprKind::Block { .. }
                                        | ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            ..
                                        }
                                )
                                && super::ast_util::expr_has_untyped_num_lit(cur)
                        }
                }
                ExprKind::AssertEq(ae) => {
                    super::ast_util::expr_has_untyped_num_lit(&ae.lhs)
                        || super::ast_util::expr_has_untyped_num_lit(&ae.rhs)
                }
                _ => false,
            }
        };
        let has_block_closure_arg = {
            fn is_block_with_untyped_closure(e: &Expr) -> bool {
                let ExprKind::Block { block, .. } = &e.kind else {
                    return false;
                };
                let Some(tail) = block.tail.as_deref() else {
                    return false;
                };
                match &tail.kind {
                    ExprKind::Closure { params, .. } => params
                        .iter()
                        .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer)),
                    ExprKind::Block { .. } => is_block_with_untyped_closure(tail),
                    _ => false,
                }
            }
            match &expr.kind {
                ExprKind::Call { args, .. } => args.iter().any(is_block_with_untyped_closure),
                ExprKind::MethodCall(mc) => mc.args.iter().any(is_block_with_untyped_closure),
                _ => false,
            }
        };
        let has_unbound_nested_arg = match &expr.kind {
            ExprKind::MethodCall(mc) => mc.args.iter().any(|a| {
                super::ast_util::expr_needs_inference_hint(a)
                    || self.expr_has_unbound_generic_ret(a)
            }),
            ExprKind::Call { args, .. } => args.iter().any(|a| {
                super::ast_util::expr_needs_inference_hint(a)
                    || self.expr_has_unbound_generic_ret(a)
            }),
            ExprKind::AssertEq(ae) => {
                super::ast_util::expr_needs_inference_hint(&ae.lhs)
                    || self.expr_has_unbound_generic_ret(&ae.lhs)
                    || super::ast_util::expr_needs_inference_hint(&ae.rhs)
                    || self.expr_has_unbound_generic_ret(&ae.rhs)
            }
            _ => false,
        };
        let ekey = crate::rust::sema::infer_cx::solve_expr::expr_key(expr);
        let saved_in_solved_tree = self.in_solved_tree;
        let saved_root_hints = if !self.in_solved_tree
            && self.solved_hint(ekey).is_none()
            && (expected.is_some()
                || self.expected_closure_sig.is_some()
                || self.try_ok_hint.is_some()
                || self.try_err_hint.is_some()
                || self.expected_partial_ty.is_some()
                || rpit_constraint.is_some()
                || has_untyped_num_arg
                || has_chained_fn_call
                || has_block_closure_arg
                || has_unbound_nested_arg)
            && is_combinator_root
        {
            let cur_csig = self.expected_closure_sig.clone();
            let cur_tok = self.try_ok_hint;
            let cur_terr = self.try_err_hint;
            let cur_ep = self.expected_partial_ty.clone();
            let solved = crate::rust::sema::infer_cx::solve_expr::solve_generic_call_tree(
                self,
                expr,
                expected,
                cur_csig.as_ref(),
                cur_tok,
                cur_terr,
                rpit_constraint.as_ref().map(|(te, m)| (te, *m)),
                cur_ep.as_ref().map(|(m, te, _)| (te, *m)),
            );
            if !solved.is_empty() {
                let prev = core::mem::take(&mut self.solved_call_hints);
                self.solved_call_hints = prev.clone();
                for (k, v) in solved {
                    self.solved_call_hints.entry(k).or_insert(v);
                }
                self.in_solved_tree = true;
                Some(prev)
            } else {
                None
            }
        } else {
            None
        };

        let saved_rpit_active = self.rpit_ret_active;
        let pass_rpit_to_block =
            saved_rpit_active && matches!(&expr.kind, ExprKind::Block { label: None, .. });
        self.rpit_ret_active = pass_rpit_to_block;
        let saved_expr_key = self.current_expr_key;
        self.current_expr_key = ekey;

        // The type that the whole body gives this expression; the caller coerces it.
        let body_ty = self.body_type(ekey);
        let mut eff_expected = body_ty.or(expected);
        let saved_solved_ctx = if let Some(hint) = self.solved_hint(ekey).cloned() {
            if eff_expected.is_none()
                && let Some(et) = hint.expected_ty
                && !self.sema.types.is_unsized(et)
                && match &expr.kind {
                    ExprKind::Path { .. }
                    | ExprKind::StructLit(_)
                    | ExprKind::Closure { .. }
                    | ExprKind::Range { .. }
                    | ExprKind::Array(_)
                    | ExprKind::Tuple(_) => true,
                    ExprKind::Call { callee, .. } => matches!(
                        &callee.kind,
                        ExprKind::Path { segs, args }
                            if (segs.len() >= 2
                                || self
                                    .sema
                                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    .is_some())
                                && args.parent_ty_args().is_empty()
                                && args.ty_args().is_empty()
                    ),
                    ExprKind::MethodCall(mc) => {
                        mc.ty_args.is_empty()
                            && matches!(
                                mc.method.as_str(),
                                "into"
                                    | "try_into"
                                    | "ok"
                                    | "collect"
                                    | "try_collect"
                                    | "parse"
                                    | "as_ref"
                                    | "as_mut"
                                    | "borrow"
                                    | "borrow_mut"
                            )
                    }
                    ExprKind::IntLit { suffix: None, .. } => self.sema.types.is_int(et),
                    ExprKind::FloatLit(fl) if fl.suffix.is_none() => self.sema.types.is_float(et),
                    _ => false,
                }
            {
                eff_expected = Some(et);
            }
            if matches!(
                expr.kind,
                ExprKind::Call { .. }
                    | ExprKind::MethodCall(_)
                    | ExprKind::Closure { .. }
                    | ExprKind::Path { .. }
            ) && let Some(csig) = hint.expected_closure_sig
            {
                let prev_csig = self.expected_closure_sig.take();
                let prev_tok = self.try_ok_hint.take();
                let merged = match (&prev_csig, &csig) {
                    _ if self.body_types.is_some() => csig,
                    (Some((pp, Some(pr))), _) if pp.len() == csig.0.len() => {
                        (pp.clone(), Some(*pr))
                    }
                    (Some((pp, None)), (_, Some(sr))) if pp.len() == csig.0.len() => {
                        (pp.clone(), Some(*sr))
                    }
                    (Some((pp, None)), (_, None)) if pp.len() == csig.0.len() => (pp.clone(), None),
                    _ => csig,
                };
                self.expected_closure_sig = Some(merged);
                Some((prev_csig, prev_tok))
            } else {
                None
            }
        } else {
            None
        };

        let res = self.check_expr_core(expr, eff_expected);

        self.current_expr_key = saved_expr_key;
        self.rpit_ret_active = saved_rpit_active;
        if let Some((prev_csig, prev_tok)) = saved_solved_ctx {
            self.expected_closure_sig = prev_csig;
            self.try_ok_hint = prev_tok;
        }
        if let Some(prev_hints) = saved_root_hints {
            self.solved_call_hints = prev_hints;
        }
        self.in_solved_tree = saved_in_solved_tree;
        res
    }

    fn check_expr_core(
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
                    kind: HirExprKind::IntLit(value.get() as i128),
                    ty,
                    span,
                })
            }
            ExprKind::FloatLit(__fl) => {
                let FloatLitExpr { value, suffix, raw } = __fl.as_ref();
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
            ExprKind::CStrLit(b) => Ok(HirExpr {
                kind: HirExprKind::ByteStrLit([b.as_slice(), &[0]].concat()),
                ty: self.sema.c_str_ref_ty(span)?,
                span,
            }),
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                self.check_path_expr(segs, parent_ty_args, ty_args, expected, span)
            }
            ExprKind::QualifiedPath(__qe) => {
                let QualifiedPathExpr {
                    self_ty: qself,
                    trait_path,
                    trait_args,
                    item,
                    ty_args,
                } = __qe.as_ref();
                self.check_qualified_path_expr(
                    qself,
                    trait_path.as_deref(),
                    trait_args,
                    item,
                    ty_args,
                    expected,
                    span,
                )
            }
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
                Ok(self.sema.const_val_to_hir(&cv, cty, span))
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
                            block: Box::new(hb),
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
                            block: Box::new(hb),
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
            } => self.check_if_expr(cond, then_blk, else_expr.as_deref(), expected, span),
            ExprKind::Let { pat, scrutinee } => self.check_let_expr(pat, scrutinee, None, span),
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                self.check_if_let_expr(
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr.as_deref(),
                    expected,
                    span,
                )
            }
            ExprKind::Match { scrutinee, arms } => {
                self.check_match_expr(scrutinee, arms, expected, span)
            }
            ExprKind::Loop { label, body } => {
                self.check_loop_expr(label.clone(), body, expected, span)
            }
            ExprKind::While(__wh) => {
                let WhileExpr { label, cond, body } = __wh.as_ref();
                self.check_while_expr(label.clone(), cond, body, span)
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    label,
                    pat,
                    scrutinee,
                    body,
                } = __wl.as_ref();
                self.check_while_let_expr(label.clone(), pat, scrutinee, body, span)
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    label,
                    pat,
                    iter,
                    body,
                } = __fe.as_ref();
                self.check_for_loop(label.clone(), pat, iter, body, span)
            }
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
            ExprKind::Return { value } => self.check_return_expr(value.as_deref(), span),
            ExprKind::Unary { op, expr: inner } => {
                self.check_unary_expr(*op, inner, expected, span)
            }
            ExprKind::Binary { op, lhs, rhs } => {
                self.check_binary_expr(*op, lhs, rhs, expected, span)
            }
            ExprKind::Assign { lhs, rhs } => self.check_assign_expr(lhs, rhs, span),
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                self.check_compound_assign_expr(*op, lhs, rhs, span)
            }
            ExprKind::Cast { expr: inner, ty } => self.check_cast_expr(inner, ty, expected, span),
            ExprKind::Call { callee, args } => self.check_call_expr(callee, args, expected, span),
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref();
                self.check_method_call(receiver, method, ty_args, args, expected, span)
            }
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
                    && let ExprKind::MethodCall(__mc) = &fb.kind
                    && let MethodCallExpr {
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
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
                        ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
                let mut sibling_bound_ty: Option<TypeId> = None;
                for pass in [false, true] {
                    for (i, e) in elems.iter().enumerate() {
                        let deferred =
                            exp_elems.is_none() && elems.len() == 2 && is_bare_unbounded(e);
                        if deferred != pass {
                            continue;
                        }
                        let et = exp_elems
                            .as_ref()
                            .map(|v| v[i])
                            .or_else(|| {
                                (self.scopes.len() <= 2
                                    && self.hint_partial_tuple_slots.len() == elems.len())
                                .then(|| self.hint_partial_tuple_slots[i])
                                .flatten()
                            })
                            .or(if deferred { sibling_bound_ty } else { None });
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
                        let he_res = self.check_expr(e, et);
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
                if let Some(et) = exp_elem
                    && let ExprKind::Tuple(ts) = &elems[0].kind
                {
                    let bad_tuple = match self.sema.types.get(et) {
                        TypeKind::Tuple(tt) if tt.elems.len() == ts.len() => {
                            let ogid = self.sema.core_option_gid();
                            ts.iter().zip(tt.elems.iter()).any(|(slot_e, &slot_ty)| {
                                super::ast_util::is_bare_none_path(slot_e)
                                    && ogid.is_some_and(|og| {
                                        !self.sema.mono_type_origin.get(&slot_ty).is_some_and(
                                            |(g, _)| self.sema.unwrap_generic_type_alias(*g) == og,
                                        )
                                    })
                            })
                        }
                        _ => true,
                    };
                    if bad_tuple {
                        exp_elem = None;
                    }
                }
                let first_is_uninst_generic_assoc = matches!(
                    &elems[0].kind,
                    ExprKind::Path { segs, args: __pa }
                        if segs.len() >= 2
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                                .is_some()
                );
                let is_unbound_as_ref = |e: &Expr| {
                    matches!(
                        &e.kind,
                        ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                            method,
                            ty_args,
                            args,
                            ..
                        } = __mc.as_ref(); method == "as_ref" && ty_args.is_empty() && args.is_empty() })
                };
                let has_untyped_closure_arg = |e: &Expr| -> bool {
                    fn walk(e: &Expr) -> bool {
                        match &e.kind {
                            ExprKind::Closure { params, .. } => params
                                .iter()
                                .any(|p| p.ty.as_ref().is_none_or(type_expr_has_infer)),
                            ExprKind::Call { args, .. } => args.iter().any(walk),
                            ExprKind::MethodCall(__mc) => {
                                let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                                walk(receiver) || args.iter().any(walk)
                            }
                            _ => false,
                        }
                    }
                    walk(e)
                };
                fn elem_needs_hint(bc: &mut BodyChecker<'_>, e: &Expr) -> bool {
                    if is_untyped_num_lit(e)
                        || expr_needs_inference_hint(e)
                        || bc.expr_has_unbound_generic_ret(e)
                    {
                        return true;
                    }
                    match &e.kind {
                        ExprKind::Tuple(ts) => ts.iter().any(|t| elem_needs_hint(bc, t)),
                        _ => false,
                    }
                }
                let first_needs_hint = elem_needs_hint(self, &elems[0])
                    || first_is_uninst_generic_assoc
                    || is_unbound_as_ref(&elems[0])
                    || has_untyped_closure_arg(&elems[0]);
                if exp_elem.is_none() && first_needs_hint {
                    let refs: Vec<&Expr> = elems.iter().filter(|e| !is_unbound_as_ref(e)).collect();
                    if !refs.is_empty() {
                        exp_elem = self.infer_common_array_elem_ty(&refs, span, false);
                    }
                    if exp_elem.is_none() && elems.len() >= 2 {
                        exp_elem = crate::rust::sema::infer_cx::solve_expr::solve_array_elem_ty(
                            self, expr, span,
                        );
                    }
                    if exp_elem.is_none() && self.solves_locally() && !refs.is_empty() {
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
                let deref_tid_lub = self.sema.core_trait_id("ops", "Deref");
                for (idx_e, e) in elems.iter().enumerate().skip(1) {
                    let he = if prechecked.as_ref().is_some_and(|(pi, _)| *pi == idx_e) {
                        prechecked.take().unwrap().1
                    } else if exp_elem.is_none() {
                        match self.check_expr(e, Some(ety)) {
                            Ok(h) => h,
                            Err(_) => self.check_expr(e, None)?,
                        }
                    } else {
                        self.check_expr(e, Some(ety))?
                    };
                    if exp_elem.is_none()
                        && he.ty != ety
                        && self.coerce_expr(he.clone(), ety).is_err()
                    {
                        let lub = if ety == TY_NEVER {
                            Some(he.ty)
                        } else if he.ty == TY_NEVER {
                            Some(ety)
                        } else {
                            match (
                                self.sema.types.get(ety).clone(),
                                self.sema.types.get(he.ty).clone(),
                            ) {
                                (
                                    TypeKind::Ref {
                                        mutable: m1,
                                        inner: i1,
                                    },
                                    TypeKind::Ref {
                                        mutable: m2,
                                        inner: i2,
                                    },
                                ) => {
                                    let m = m1 && m2;
                                    if i1 == i2 {
                                        Some(self.sema.types.intern_ref(m, i1))
                                    } else {
                                        match (
                                            self.sema.types.get(i1).clone(),
                                            self.sema.types.get(i2).clone(),
                                        ) {
                                            (
                                                TypeKind::Array { elem: e1, .. },
                                                TypeKind::Slice(e2),
                                            )
                                            | (
                                                TypeKind::Slice(e1),
                                                TypeKind::Array { elem: e2, .. },
                                            )
                                            | (
                                                TypeKind::Array { elem: e1, .. },
                                                TypeKind::Array { elem: e2, .. },
                                            ) if e1 == e2 => {
                                                let sl = self.sema.types.intern_slice(e1);
                                                Some(self.sema.types.intern_ref(m, sl))
                                            }
                                            _ => {
                                                let deref_reaches = |sema: &mut crate::rust::sema::Sema,
                                                                     mut src: TypeId,
                                                                     dst: TypeId| {
                                                    let Some(dtid) = deref_tid_lub else {
                                                        return false;
                                                    };
                                                    for _ in 0..4 {
                                                        let Some(next) = sema.resolve_assoc_type(
                                                            src,
                                                            Some(dtid),
                                                            "Target",
                                                        ) else {
                                                            break;
                                                        };
                                                        if next == dst {
                                                            return true;
                                                        }
                                                        if next == src {
                                                            break;
                                                        }
                                                        src = next;
                                                    }
                                                    false
                                                };
                                                if !m && deref_reaches(self.sema, i1, i2) {
                                                    Some(self.sema.types.intern_ref(false, i2))
                                                } else if !m && deref_reaches(self.sema, i2, i1) {
                                                    Some(self.sema.types.intern_ref(false, i1))
                                                } else {
                                                    None
                                                }
                                            }
                                        }
                                    }
                                }
                                (
                                    TypeKind::Ptr {
                                        mutable: m1,
                                        inner: i1,
                                    },
                                    TypeKind::Ptr {
                                        mutable: m2,
                                        inner: i2,
                                    },
                                ) if i1 == i2 => Some(self.sema.types.intern_ptr(m1 && m2, i1)),
                                _ => None,
                            }
                        };
                        if let Some(new_ety) = lub
                            && new_ety != ety
                            && let Ok(new_he) = self.coerce_expr(he.clone(), new_ety)
                        {
                            let mut re_out = Vec::with_capacity(out.len() + 1);
                            let mut all_ok = true;
                            for prev in &out {
                                if let Ok(rp) = self.coerce_expr(prev.clone(), new_ety) {
                                    re_out.push(rp);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok {
                                ety = new_ety;
                                out = re_out;
                                out.push(new_he);
                                continue;
                            }
                        }
                    }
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
                    ExprKind::Path { segs, args: __pa }
                        if segs.len() == 1
                            && segs[0] == "_"
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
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
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path,
                    ty_args,
                    fields,
                    base,
                } = __sl.as_ref();
                self.check_struct_lit(path, ty_args, fields, base.as_deref(), expected, span)
            }
            ExprKind::Closure {
                is_move,
                params,
                ret,
                body,
            } => self.check_closure_expr(*is_move, params, ret.as_deref(), body, expected, span),
            ExprKind::Async(__ae) => {
                let AsyncExpr {
                    is_move,
                    ret,
                    body,
                    capture_all_locals,
                } = __ae.as_ref();
                self.check_async_expr(
                    *is_move,
                    ret.as_deref(),
                    body,
                    *capture_all_locals,
                    expected,
                    span,
                )
            }
            ExprKind::FormatPrint(__fp) => {
                let FormatPrintExpr {
                    stderr,
                    newline,
                    fmt,
                    args,
                } = __fp.as_ref();
                self.check_format_print(*stderr, *newline, fmt, args, span)
            }
            ExprKind::NakedAsm(__na) => {
                let NakedAsmExpr {
                    templates,
                    operands,
                    options,
                } = __na.as_ref();
                self.check_naked_asm(templates, operands, options, span)
            }
            ExprKind::InlineAsm(__ia) => {
                let InlineAsmExpr {
                    templates,
                    operands,
                    clobber_abis,
                    options,
                    ..
                } = __ia.as_ref();
                self.check_inline_asm(templates, operands, clobber_abis, options, span)
            }
            ExprKind::FormatWrite(__fw) => {
                let FormatWriteExpr {
                    target,
                    newline,
                    fmt,
                    args,
                    ..
                } = __fw.as_ref();
                self.check_format_write(target, *newline, fmt, args, span)
            }
            ExprKind::Try(inner) => self.check_try_expr(inner, expected, span),
            ExprKind::TryBlock(__tb) => {
                let TryBlockExpr { ty, body } = __tb.as_ref();
                self.check_try_block(ty.as_deref(), body, expected, span)
            }
            ExprKind::Panic(__pe) => {
                let PanicExpr { fmt, args } = __pe.as_ref();
                self.check_panic_expr(fmt.as_deref(), args, span)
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
            ExprKind::AssertEq(__aq) => {
                let AssertEqExpr {
                    is_ne,
                    lhs,
                    rhs,
                    msg,
                } = __aq.as_ref();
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
                let lhs_has_untyped_num = super::ast_util::expr_has_untyped_num_lit(lhs);
                let rhs_has_untyped_num = super::ast_util::expr_has_untyped_num_lit(rhs);
                let check_rhs_first = (is_bare_none_path(lhs) && !is_bare_none_path(rhs))
                    || (lhs_unbound && !rhs_unbound && !rhs_needs && !rhs_has_untyped_num)
                    || (lhs_unbound
                        && !rhs_unbound
                        && !rhs_has_untyped_num
                        && self.quick_infer_expr_ty(rhs).is_some())
                    || (lhs_needs && !rhs_needs && !rhs_has_untyped_num)
                    || (lhs_untyped
                        && !rhs_untyped
                        && !rhs_has_untyped_num
                        && self.quick_infer_expr_ty(rhs).is_some());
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
                    let ExprKind::MethodCall(__mc) = &a.kind else {
                        return None;
                    };
                    let MethodCallExpr { receiver, .. } = __mc.as_ref();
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
                                    let ExprKind::Path { segs, args: __pa } =
                                        &block.tail.as_deref()?.kind
                                    else {
                                        return None;
                                    };
                                    let parent_ty_args = __pa.parent_ty_args();
                                    let ty_args = __pa.ty_args();
                                    if segs.len() != 1
                                        || !parent_ty_args.is_empty()
                                        || !ty_args.is_empty()
                                    {
                                        return None;
                                    }
                                    let tname = &segs[0];
                                    block.stmts.iter().rev().find_map(|st| {
                                        let StmtKind::Let(__ls) = &st.kind else {
                                            return None;
                                        };
                                        let LetStmt {
                                            pat,
                                            init: Some(ie),
                                            ..
                                        } = __ls.as_ref()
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
                    let lhint = if lhs_needs || lhs_has_untyped_num {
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
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method, ty_args, args, .. } = __mc.as_ref(); method == "parse" && ty_args.is_empty() && args.is_empty() })
                        || (lhs_unbound
                            && matches!(
                                &lhs.kind,
                                ExprKind::Call { callee, .. }
                                    if matches!(
                                        &callee.kind,
                                        ExprKind::Path { args: __pa, .. } if __pa.ty_args().is_empty()
                                    )
                            )))
                        && let ExprKind::Call {
                            callee,
                            args: rargs,
                        } = &rhs.kind
                        && rargs.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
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
                    let rhint = if rhs_needs || rhs_has_untyped_num {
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
                                kind: HirExprKind::AssertEq(Box::new(HirAssertEq {
                                    is_ne: false,
                                    lhs: Box::new(cmp_call),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::BoolLit(true),
                                        ty: TY_BOOL,
                                        span,
                                    }),
                                    msg: msg.clone(),
                                })),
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
                                    kind: HirExprKind::AssertEq(Box::new(HirAssertEq {
                                        is_ne: false,
                                        lhs: Box::new(cmp_call),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::BoolLit(true),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        msg: msg.clone(),
                                    })),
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
                            kind: HirExprKind::AssertEq(Box::new(HirAssertEq {
                                is_ne: false,
                                lhs: Box::new(cmp_call),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::BoolLit(true),
                                    ty: TY_BOOL,
                                    span,
                                }),
                                msg: msg.clone(),
                            })),
                            ty: TY_UNIT,
                            span,
                        });
                    }
                }
                Ok(HirExpr {
                    kind: HirExprKind::AssertEq(Box::new(HirAssertEq {
                        is_ne: *is_ne,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                        msg: msg.clone(),
                    })),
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
}
