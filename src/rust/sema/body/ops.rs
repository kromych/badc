//! Binary, unary, and compound-assign operator trait dispatch, `Index`, `Deref`, and `Into`.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    is_bare_none_path, is_untyped_float_expr, is_untyped_int_expr, is_untyped_num_lit,
};

impl<'a> BodyChecker<'a> {
    pub(super) fn check_let_expr(
        &mut self,
        pat: &Pat,
        scrutinee: &Expr,
        scrut_exp: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let hs = self.check_expr(scrutinee, scrut_exp)?;
        let hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
        let sty = hs.ty;
        if sty == TY_NEVER {
            return Ok(hs);
        }
        let hpat = self.check_pat(pat, sty)?;
        Ok(HirExpr {
            kind: HirExprKind::Match(Box::new(HirMatch {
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
                drop_before_else: false,
            })),
            ty: TY_BOOL,
            span,
        })
    }

    pub(super) fn check_if_cond_with_then(
        &mut self,
        cond: &Expr,
        then_blk: &Block,
        then_expected: Option<TypeId>,
    ) -> Result<HirExpr, RustError> {
        match &cond.kind {
            ExprKind::Let { pat, scrutinee } => {
                let scrut_exp =
                    self.infer_let_scrutinee_hint(pat, scrutinee, then_blk, then_expected);
                self.check_let_expr(pat, scrutinee, scrut_exp, cond.span)
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                let hl = self.check_log_and_lhs(lhs, rhs)?;
                let hr = self.check_if_cond_with_then(rhs, then_blk, then_expected)?;
                Ok(HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::LogAnd,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    ty: TY_BOOL,
                    span: cond.span,
                })
            }
            _ => self.check_expr(cond, Some(TY_BOOL)),
        }
    }

    fn check_log_and_lhs(&mut self, lhs: &Expr, rhs_hint: &Expr) -> Result<HirExpr, RustError> {
        match &lhs.kind {
            ExprKind::Let { pat, scrutinee } => {
                let rhs_blk = Block {
                    stmts: Vec::new(),
                    tail: Some(Box::new(rhs_hint.clone())),
                    items: None,
                    span: rhs_hint.span,
                };
                let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, &rhs_blk, None);
                self.check_let_expr(pat, scrutinee, scrut_exp, lhs.span)
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs: ll,
                rhs: lr,
            } if matches!(lr.kind, ExprKind::Let { .. }) => {
                let hl = self.check_log_and_lhs(ll, lr)?;
                let hr = self.check_log_and_lhs(lr, rhs_hint)?;
                Ok(HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::LogAnd,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    ty: TY_BOOL,
                    span: lhs.span,
                })
            }
            _ => self.check_expr(lhs, Some(TY_BOOL)),
        }
    }

    pub(super) fn check_binary_expr(
        &mut self,
        op: BinOpKind,
        lhs: &Expr,
        rhs: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            let hl = if op == BinOpKind::LogAnd {
                self.check_log_and_lhs(lhs, rhs)?
            } else {
                self.check_expr(lhs, Some(TY_BOOL))?
            };
            let hr = self.check_expr(rhs, Some(TY_BOOL))?;
            return Ok(HirExpr {
                kind: HirExprKind::Binary {
                    op,
                    lhs: Box::new(hl),
                    rhs: Box::new(hr),
                },
                ty: TY_BOOL,
                span,
            });
        }

        let is_cmp = matches!(
            op,
            BinOpKind::Eq
                | BinOpKind::Ne
                | BinOpKind::Lt
                | BinOpKind::Le
                | BinOpKind::Gt
                | BinOpKind::Ge
        );
        let is_shift = matches!(op, BinOpKind::Shl | BinOpKind::Shr);

        // If `lhs` is an unsuffixed integer/float literal or unannotated `None` and `rhs` has a concrete
        // type (or `expected` provides one), infer symmetrically so `0 < n` and `None == opt` work!
        fn is_ctor_with_untyped(e: &Expr) -> bool {
            let ExprKind::Call { callee, args } = &e.kind else {
                return false;
            };
            if args.len() != 1 {
                return false;
            }
            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                return false;
            };
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            let arg0 = match &args[0].kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => inner.as_ref(),
                _ => &args[0],
            };
            let arg0_needs_hint = is_untyped_num_lit(arg0)
                || is_untyped_int_expr(arg0)
                || is_bare_none_path(arg0)
                || super::ast_util::expr_needs_inference_hint(arg0)
                || matches!(
                    &arg0.kind,
                    ExprKind::Call { callee: ic, .. }
                        if matches!(
                            &ic.kind,
                            ExprKind::Path { segs: isegs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && isegs.len() >= 2
                                    && matches!(
                                        isegs.last().map(String::as_str),
                                        Some("Left" | "Right" | "Ok" | "Err")
                                    )
                        )
                );
            parent_ty_args.is_empty()
                && ty_args.is_empty()
                && matches!(segs.last().map(String::as_str), Some("Some" | "Ok" | "Err"))
                && arg0_needs_hint
        }
        fn is_untyped_int_tuple(e: &Expr) -> bool {
            matches!(
                &e.kind,
                ExprKind::Tuple(es)
                    if !es.is_empty()
                        && es.iter().all(|x| is_untyped_int_expr(x) || is_untyped_num_lit(x))
            )
        }
        fn is_untyped_array_index(e: &Expr) -> bool {
            if let ExprKind::Index { base, .. } = &e.kind
                && let ExprKind::Array(es) = &base.kind
                && !es.is_empty()
                && es
                    .iter()
                    .all(|x| is_untyped_int_expr(x) || is_untyped_num_lit(x))
            {
                true
            } else {
                false
            }
        }
        fn is_black_box_untyped(e: &Expr) -> bool {
            let ExprKind::Call { callee, args } = &e.kind else {
                return false;
            };
            if args.len() != 1 {
                return false;
            }
            matches!(
                &callee.kind,
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("black_box")
            ) && (is_untyped_num_lit(&args[0])
                || is_untyped_int_expr(&args[0])
                || is_untyped_float_expr(&args[0]))
        }
        let lhs_is_untyped = is_untyped_num_lit(lhs)
            || is_untyped_int_expr(lhs)
            || is_untyped_array_index(lhs)
            || is_black_box_untyped(lhs)
            || is_bare_none_path(lhs)
            || (is_cmp && (is_ctor_with_untyped(lhs) || is_untyped_int_tuple(lhs)));
        let rhs_is_untyped = is_untyped_num_lit(rhs)
            || is_untyped_int_expr(rhs)
            || is_untyped_array_index(rhs)
            || is_black_box_untyped(rhs)
            || is_bare_none_path(rhs)
            || (is_cmp && (is_ctor_with_untyped(rhs) || is_untyped_int_tuple(rhs)));
        if matches!(op, BinOpKind::Eq | BinOpKind::Ne) {
            let deferred_opt_local = |this: &Self, e: &Expr| -> Option<LocalId> {
                let ExprKind::Path { segs, args: __pa } = &e.kind else {
                    return None;
                };
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if segs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                    return None;
                }
                let (lid, _) = this.lookup_local(&segs[0])?;
                let d = this.deferred_empty_vecs.get(&lid)?;
                (d.resolved_ty.is_none() && Some(d.container_gid) == this.sema.core_option_gid())
                    .then_some(lid)
            };
            if let Some(lid) = deferred_opt_local(self, lhs)
                && !is_bare_none_path(rhs)
            {
                let hr = self.check_expr(rhs, None)?;
                if self
                    .sema
                    .mono_type_origin
                    .get(&hr.ty)
                    .is_some_and(|(g, _)| Some(*g) == self.sema.core_option_gid())
                {
                    let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                    let real_init = self.check_expr(&init_ast, Some(hr.ty))?;
                    self.locals[lid.0 as usize].ty = hr.ty;
                    if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                        d.resolved_ty = Some(hr.ty);
                        d.resolved_init = Some(real_init);
                    }
                }
            } else if let Some(lid) = deferred_opt_local(self, rhs)
                && !is_bare_none_path(lhs)
            {
                let hl = self.check_expr(lhs, None)?;
                if self
                    .sema
                    .mono_type_origin
                    .get(&hl.ty)
                    .is_some_and(|(g, _)| Some(*g) == self.sema.core_option_gid())
                {
                    let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                    let real_init = self.check_expr(&init_ast, Some(hl.ty))?;
                    self.locals[lid.0 as usize].ty = hl.ty;
                    if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                        d.resolved_ty = Some(hl.ty);
                        d.resolved_init = Some(real_init);
                    }
                }
            }
        }
        let exp_is_num_or_bool =
            expected.is_some_and(|t| self.sema.types.is_numeric(t) || t == TY_BOOL);
        fn is_ok_ctor_call(e: &Expr) -> Option<&Expr> {
            let ExprKind::Call { callee, args } = &e.kind else {
                return None;
            };
            if args.len() != 1 {
                return None;
            }
            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                return None;
            };
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().map(String::as_str) == Some("Ok")
            {
                Some(&args[0])
            } else {
                None
            }
        }
        fn is_ok_as_deref_call(e: &Expr) -> bool {
            if let ExprKind::MethodCall(__mc) = &e.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref()
                && matches!(method.as_str(), "as_deref" | "as_deref_mut")
                && ty_args.is_empty()
                && args.is_empty()
            {
                is_ok_ctor_call(receiver).is_some()
            } else {
                false
            }
        }
        let (hl, hr) = if is_cmp && !lhs_is_untyped && is_ok_as_deref_call(rhs) {
            let hl = self.check_expr(lhs, None)?;
            let hr = self.check_expr(rhs, Some(hl.ty))?;
            (hl, hr)
        } else if is_cmp && !rhs_is_untyped && is_ok_as_deref_call(lhs) {
            let hr = self.check_expr(rhs, None)?;
            let hl = self.check_expr(lhs, Some(hr.ty))?;
            (hl, hr)
        } else if is_cmp
            && let Some(ok_arg) = is_ok_ctor_call(lhs)
            && self.expr_has_unbound_generic_ret(rhs)
            && let Some(ok_ty) = self.quick_infer_expr_ty(ok_arg)
            && let Some(rgid) = self.sema.core_result_gid()
            && let Ok(res_hint) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(TY_UNIT)],
                span,
            )
            && let Ok(hr) = self.check_expr(rhs, Some(res_hint))
        {
            let hl = self.check_expr(lhs, Some(hr.ty))?;
            (hl, hr)
        } else if is_cmp
            && let Some(ok_arg) = is_ok_ctor_call(rhs)
            && self.expr_has_unbound_generic_ret(lhs)
            && let Some(ok_ty) = self.quick_infer_expr_ty(ok_arg)
            && let Some(rgid) = self.sema.core_result_gid()
            && let Ok(res_hint) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(TY_UNIT)],
                span,
            )
            && let Ok(hl) = self.check_expr(lhs, Some(res_hint))
        {
            let hr = self.check_expr(rhs, Some(hl.ty))?;
            (hl, hr)
        } else if is_cmp
            && let ExprKind::Call { callee, args } = &rhs.kind
            && args.len() == 1
            && matches!(
                &callee.kind,
                ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
            )
            && self.expr_has_unbound_generic_ret(lhs)
            && let Some(some_ty) = self.quick_infer_expr_ty(&args[0])
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(opt_hint) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(some_ty)], span)
            && let Ok(hl) = self.check_expr(lhs, Some(opt_hint))
        {
            let hr = self.check_expr(rhs, Some(hl.ty))?;
            (hl, hr)
        } else if is_cmp
            && let ExprKind::Call { callee, args } = &lhs.kind
            && args.len() == 1
            && matches!(
                &callee.kind,
                ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
            )
            && self.expr_has_unbound_generic_ret(rhs)
            && let Some(some_ty) = self.quick_infer_expr_ty(&args[0])
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(opt_hint) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(some_ty)], span)
            && let Ok(hr) = self.check_expr(rhs, Some(opt_hint))
        {
            let hl = self.check_expr(lhs, Some(hr.ty))?;
            (hl, hr)
        } else if !is_shift && (is_cmp || !exp_is_num_or_bool) && lhs_is_untyped && !rhs_is_untyped
        {
            let mut hr = self.check_expr(rhs, None)?;
            if !is_cmp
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
            let mut l_exp_for_trait: Option<TypeId> = None;
            if !is_cmp
                && !self.sema.types.is_numeric(hr.ty)
                && hr.ty != TY_BOOL
                && (super::ast_util::is_untyped_int_expr(lhs)
                    || super::ast_util::is_untyped_float_expr(lhs))
            {
                let want_int = super::ast_util::is_untyped_int_expr(lhs);
                let trait_name = match op {
                    BinOpKind::Add => Some("Add"),
                    BinOpKind::Sub => Some("Sub"),
                    BinOpKind::Mul => Some("Mul"),
                    BinOpKind::Div => Some("Div"),
                    BinOpKind::Rem => Some("Rem"),
                    BinOpKind::BitAnd => Some("BitAnd"),
                    BinOpKind::BitOr => Some("BitOr"),
                    BinOpKind::BitXor => Some("BitXor"),
                    _ => None,
                };
                let mut uniq_num: Option<TypeId> = None;
                let mut multi = false;
                if let Some(tname) = trait_name
                    && let Some(tid) = self.resolve_core_ops_trait(tname)
                {
                    self.sema.sync_trait_impl_index();
                    if let Some(t_impls) = self.sema.trait_impls_by_trait.get(&tid).cloned() {
                        for idx in t_impls {
                            let imp_ref = &self.sema.trait_impls[idx];
                            let imp_mod = imp_ref.mod_id;
                            let block = alloc::rc::Rc::clone(&imp_ref.block);
                            let Some((_, ref imp_targs)) = block.trait_path else {
                                continue;
                            };
                            let (lhs_ty, rhs_matches) = if block.generics.is_empty() {
                                let Ok(lt) = self.sema.resolve_type(&block.target, imp_mod, None)
                                else {
                                    continue;
                                };
                                let rt = if let Some(GenericArg::Type(rte)) = imp_targs.first() {
                                    self.sema.resolve_type(rte, imp_mod, Some(lt)).ok()
                                } else {
                                    Some(lt)
                                };
                                (lt, rt == Some(hr.ty))
                            } else {
                                let Some(GenericArg::Type(rte)) = imp_targs.first() else {
                                    continue;
                                };
                                let Some(subst) = self.sema.match_impl_target(
                                    &block.generics,
                                    rte,
                                    hr.ty,
                                    imp_mod,
                                ) else {
                                    continue;
                                };
                                self.sema.push_subst(subst);
                                let lt_opt =
                                    self.sema.resolve_type(&block.target, imp_mod, None).ok();
                                self.sema.pop_subst();
                                let Some(lt) = lt_opt else {
                                    continue;
                                };
                                (lt, true)
                            };
                            let kind_ok = if want_int {
                                self.sema.types.is_int(lhs_ty)
                            } else {
                                self.sema.types.is_float(lhs_ty)
                            };
                            if !kind_ok || !rhs_matches {
                                continue;
                            }
                            if let Some(prev) = uniq_num {
                                if prev != lhs_ty {
                                    multi = true;
                                    break;
                                }
                            } else {
                                uniq_num = Some(lhs_ty);
                            }
                        }
                    }
                }
                if !multi {
                    l_exp_for_trait = uniq_num;
                }
            }
            if let Some(lt) = l_exp_for_trait {
                let hl = self.check_expr(lhs, Some(lt))?;
                if let Some(call) =
                    self.try_dispatch_binary_op_trait(op, hl.clone(), hr.clone(), span)?
                {
                    return Ok(call);
                }
                (hl, hr)
            } else {
                let hl = self.check_expr(lhs, Some(hr.ty))?;
                let hl = self.coerce_expr(hl, hr.ty)?;
                (hl, hr)
            }
        } else {
            let lhs_is_ref = matches!(
                lhs.kind,
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    ..
                }
            );
            let l_exp = if is_cmp {
                if let ExprKind::MethodCall(__mc) = &lhs.kind
                    && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                    && args.is_empty()
                    && matches!(
                        method.as_str(),
                        "borrow" | "borrow_mut" | "as_ref" | "as_mut" | "into"
                    )
                {
                    self.quick_infer_expr_ty(rhs)
                } else {
                    None
                }
            } else {
                expected
                    .filter(|&t| self.sema.types.is_numeric(t) || t == TY_BOOL)
                    .map(|t| {
                        if lhs_is_ref {
                            self.sema.types.intern_ref(false, t)
                        } else {
                            t
                        }
                    })
                    .or_else(|| {
                        if !is_shift
                            && let ExprKind::MethodCall(__mc) = &lhs.kind
                            && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                            && args.is_empty()
                            && method == "into"
                        {
                            self.quick_infer_expr_ty(rhs)
                        } else if !is_cmp
                            && !is_shift
                            && !exp_is_num_or_bool
                            && expected.is_some()
                            && self.expr_has_unbound_generic_ret(lhs)
                        {
                            expected
                        } else {
                            None
                        }
                    })
            };
            let mut hl = self.check_expr(lhs, l_exp)?;
            if !is_cmp
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(hl.ty).clone()
                && (self.sema.types.is_numeric(inner) || inner == TY_BOOL)
            {
                hl = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hl),
                    },
                    ty: inner,
                    span: lhs.span,
                };
            }
            let rhs_is_ref = matches!(
                rhs.kind,
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    ..
                }
            );
            let r_exp = if is_shift {
                None
            } else if op == BinOpKind::Add && self.sema.is_string_ty(hl.ty) {
                Some(TY_STR_REF)
            } else if is_cmp
                && matches!(rhs.kind, ExprKind::Array(_) | ExprKind::ArrayRepeat { .. })
                && !super::ast_util::expr_needs_inference_hint(rhs)
            {
                None
            } else if !is_cmp
                && rhs_is_ref
                && (self.sema.types.is_numeric(hl.ty) || hl.ty == TY_BOOL)
            {
                Some(self.sema.types.intern_ref(false, hl.ty))
            } else if !is_cmp
                && !self.sema.types.is_numeric(hl.ty)
                && hl.ty != TY_BOOL
                && (super::ast_util::is_untyped_int_expr(rhs)
                    || super::ast_util::is_untyped_float_expr(rhs)
                    || super::ast_util::expr_needs_inference_hint(rhs)
                    || self.expr_has_unbound_generic_ret(rhs))
            {
                let want_int_opt = if super::ast_util::is_untyped_int_expr(rhs) {
                    Some(true)
                } else if super::ast_util::is_untyped_float_expr(rhs) {
                    Some(false)
                } else {
                    None
                };
                let trait_name = match op {
                    BinOpKind::Add => Some("Add"),
                    BinOpKind::Sub => Some("Sub"),
                    BinOpKind::Mul => Some("Mul"),
                    BinOpKind::Div => Some("Div"),
                    BinOpKind::Rem => Some("Rem"),
                    BinOpKind::BitAnd => Some("BitAnd"),
                    BinOpKind::BitOr => Some("BitOr"),
                    BinOpKind::BitXor => Some("BitXor"),
                    _ => None,
                };
                let rhs_ret_gid = if let ExprKind::Call { callee, .. } = &rhs.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let gf = &self.sema.generic_fns[gfid.0 as usize];
                    if let Some(TypeExpr {
                        kind: TypeExprKind::Path { segs: rsegs, .. },
                        ..
                    }) = &gf.decl.ret
                    {
                        self.sema
                            .resolve_generic_type_path(rsegs, gf.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let inferred = trait_name.and_then(|tname| {
                    let tid = self.resolve_core_ops_trait(tname)?;
                    self.infer_ops_rhs_for_type(hl.ty, tid, tname, want_int_opt, rhs_ret_gid, 0)
                });
                inferred.or(Some(hl.ty))
            } else if is_cmp
                && !self.sema.types.is_numeric(hl.ty)
                && hl.ty != TY_BOOL
                && (is_untyped_int_tuple(rhs)
                    || is_untyped_int_expr(rhs)
                    || is_untyped_float_expr(rhs))
            {
                let cmp_tname = match op {
                    BinOpKind::Eq | BinOpKind::Ne => "PartialEq",
                    _ => "PartialOrd",
                };
                let inferred = self
                    .resolve_core_cmp_trait(cmp_tname)
                    .and_then(|tid| self.infer_cmp_rhs_for_type(hl.ty, tid, rhs));
                inferred.or(Some(hl.ty))
            } else if !is_cmp && !self.sema.types.is_numeric(hl.ty) && hl.ty != TY_BOOL {
                None
            } else {
                Some(hl.ty)
            };
            let mut hr = if is_cmp && r_exp.is_some() {
                self.check_expr(rhs, r_exp)
                    .or_else(|_| self.check_expr(rhs, None))?
            } else {
                self.check_expr(rhs, r_exp)?
            };
            if !is_cmp
                && (self.sema.types.is_numeric(hl.ty) || hl.ty == TY_BOOL)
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
            let is_range_slice_expr = |e: &Expr| {
                matches!(
                    &e.kind,
                    ExprKind::Index { index, .. } if matches!(index.kind, ExprKind::Range { .. })
                )
            };
            let (hl, hr) = if is_cmp
                && is_range_slice_expr(lhs)
                && matches!(
                    self.sema.types.get(hr.ty),
                    TypeKind::Str | TypeKind::Slice(_)
                )
                && self.sema.types.deref_inner(hl.ty) == Some(hr.ty)
            {
                let r_ref = self.sema.types.intern_ref(false, hr.ty);
                (
                    hl,
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: Box::new(hr),
                        },
                        ty: r_ref,
                        span: rhs.span,
                    },
                )
            } else if is_cmp
                && is_range_slice_expr(rhs)
                && matches!(
                    self.sema.types.get(hl.ty),
                    TypeKind::Str | TypeKind::Slice(_)
                )
                && self.sema.types.deref_inner(hr.ty) == Some(hl.ty)
            {
                let l_ref = self.sema.types.intern_ref(false, hl.ty);
                (
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: Box::new(hl),
                        },
                        ty: l_ref,
                        span: lhs.span,
                    },
                    hr,
                )
            } else {
                (hl, hr)
            };
            if is_shift {
                (hl, hr)
            } else if op == BinOpKind::Add && self.sema.is_string_ty(hl.ty) {
                let rhs_str = self.coerce_expr(hr, TY_STR_REF)?;
                let str_ty = hl.ty;
                let s_lid = self.alloc_local(String::from("__str_add"), str_ty, true, false, span);
                let s_ref_ty = self.sema.types.intern_ref(true, str_ty);
                let push_fid = self
                    .sema
                    .get_inherent_method(str_ty, "push_str")
                    .ok_or_else(|| RustError::new(Phase::Sema, span, "missing String::push_str"))?;
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: s_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: str_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(hl)),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: HirExpr {
                                        kind: HirExprKind::CallDirect {
                                            callee: push_fid,
                                            args: vec![
                                                HirExpr {
                                                    kind: HirExprKind::Unary {
                                                        op: UnaryOp::AddrOfMut,
                                                        expr: Box::new(HirExpr {
                                                            kind: HirExprKind::Local(s_lid),
                                                            ty: str_ty,
                                                            span,
                                                        }),
                                                    },
                                                    ty: s_ref_ty,
                                                    span,
                                                },
                                                rhs_str,
                                            ],
                                        },
                                        ty: TY_UNIT,
                                        span,
                                    },
                                    span,
                                },
                            ],
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Local(s_lid),
                                ty: str_ty,
                                span,
                            })),
                            ty: str_ty,
                            span,
                        }),
                    },
                    ty: str_ty,
                    span,
                });
            } else if is_cmp
                && matches!(
                    (self.sema.types.get(hl.ty), self.sema.types.get(hr.ty)),
                    (
                        TypeKind::Ref {
                            mutable: true,
                            inner: li
                        },
                        TypeKind::Ref {
                            mutable: false,
                            inner: ri
                        }
                    ) if li == ri
                )
            {
                let hl_coerced = self.coerce_expr(hl, hr.ty)?;
                (hl_coerced, hr)
            } else if is_cmp
                && let Some(ptr_ty) = match (
                    self.sema.types.get(hl.ty).clone(),
                    self.sema.types.get(hr.ty).clone(),
                ) {
                    (TypeKind::Ptr { inner: li, .. }, TypeKind::Ref { inner: ri, .. })
                    | (TypeKind::Ref { inner: li, .. }, TypeKind::Ptr { inner: ri, .. })
                    | (TypeKind::Ptr { inner: li, .. }, TypeKind::Ptr { inner: ri, .. })
                        if li == ri && hl.ty != hr.ty =>
                    {
                        Some(self.sema.types.intern_ptr(false, li))
                    }
                    _ => None,
                }
            {
                let hl_c = self.coerce_expr(hl, ptr_ty)?;
                let hr_c = self.coerce_expr(hr, ptr_ty)?;
                (hl_c, hr_c)
            } else if is_cmp
                && hl.ty != hr.ty
                && ({
                    let mut l = hl.ty;
                    while let Some(i) = self.sema.types.deref_inner(l) {
                        l = i;
                    }
                    let mut r = hr.ty;
                    while let Some(i) = self.sema.types.deref_inner(r) {
                        r = i;
                    }
                    matches!(
                        self.sema.types.get(l),
                        TypeKind::Struct(_)
                            | TypeKind::Union(_)
                            | TypeKind::Enum(_)
                            | TypeKind::Array { .. }
                            | TypeKind::Slice(_)
                            | TypeKind::Str
                    ) || matches!(
                        self.sema.types.get(r),
                        TypeKind::Struct(_)
                            | TypeKind::Union(_)
                            | TypeKind::Enum(_)
                            | TypeKind::Array { .. }
                            | TypeKind::Slice(_)
                            | TypeKind::Str
                    )
                })
                && let Some(call) = self.try_dispatch_cmp_trait(op, hl.clone(), hr.clone(), span)?
            {
                return Ok(call);
            } else if is_cmp {
                self.normalize_eq_operands(hl, hr, span)?
            } else if ((!self.sema.types.is_numeric(hl.ty) && hl.ty != TY_BOOL)
                || (hl.ty != hr.ty && !self.sema.types.is_numeric(hr.ty) && hr.ty != TY_BOOL))
                && let Some(call) =
                    self.try_dispatch_binary_op_trait(op, hl.clone(), hr.clone(), span)?
            {
                return Ok(call);
            } else {
                let hr = self.coerce_expr(hr, hl.ty)?;
                (hl, hr)
            }
        };

        if is_cmp
            && self.should_dispatch_cmp_trait(hl.ty)
            && let Some(call) = self.try_dispatch_cmp_trait(op, hl.clone(), hr.clone(), span)?
        {
            return Ok(call);
        }

        let out_ty = if is_cmp { TY_BOOL } else { hl.ty };
        Ok(HirExpr {
            kind: HirExprKind::Binary {
                op,
                lhs: Box::new(hl),
                rhs: Box::new(hr),
            },
            ty: out_ty,
            span,
        })
    }

    pub(super) fn should_dispatch_cmp_trait(&self, ty: TypeId) -> bool {
        match self.sema.types.get(ty) {
            TypeKind::Struct(_) | TypeKind::Union(_) | TypeKind::Enum(_) => true,
            TypeKind::Ref { inner, .. } => self.should_dispatch_cmp_trait(*inner),
            TypeKind::Tuple(tt) => tt.elems.iter().any(|&e| self.should_dispatch_cmp_trait(e)),
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                self.should_dispatch_cmp_trait(*elem)
            }
            _ => false,
        }
    }

    pub(super) fn resolve_core_ops_trait(&self, name: &str) -> Option<TraitId> {
        let cm = self.sema.core_mod_id?;
        self.sema
            .resolve_trait_path(&[String::from("ops"), String::from(name)], cm)
    }

    fn resolve_core_cmp_trait(&self, name: &str) -> Option<TraitId> {
        let cm = self.sema.core_mod_id?;
        self.sema
            .resolve_trait_path(&[String::from("cmp"), String::from(name)], cm)
    }

    pub(super) fn try_dispatch_cmp_trait(
        &mut self,
        op: BinOpKind,
        lhs: HirExpr,
        rhs: HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let (trait_name, method_name, fallback_eq_negate) = match op {
            BinOpKind::Eq => ("PartialEq", "eq", false),
            BinOpKind::Ne => ("PartialEq", "ne", true),
            BinOpKind::Lt => ("PartialOrd", "lt", false),
            BinOpKind::Le => ("PartialOrd", "le", false),
            BinOpKind::Gt => ("PartialOrd", "gt", false),
            BinOpKind::Ge => ("PartialOrd", "ge", false),
            _ => return Ok(None),
        };
        let req_trait = self.resolve_core_cmp_trait(trait_name);
        let find_cmp_impl = |sema: &mut Sema, mname: &str| {
            let mut l_cands = vec![lhs.ty];
            let mut cur_l = lhs.ty;
            for _ in 0..3 {
                if let Some(ni) = sema.types.deref_inner(cur_l) {
                    l_cands.push(ni);
                    cur_l = ni;
                } else {
                    break;
                }
            }
            let mut r_cands = vec![rhs.ty];
            let mut cur_r = rhs.ty;
            for _ in 0..3 {
                if let Some(ni) = sema.types.deref_inner(cur_r) {
                    r_cands.push(ni);
                    cur_r = ni;
                } else {
                    break;
                }
            }
            if let Some(m) =
                sema.find_trait_impl_method_with_trait_args(lhs.ty, mname, req_trait, &[rhs.ty])
            {
                return Some((lhs.ty, m));
            }
            if lhs.ty != rhs.ty {
                // Rust `PartialEq`/`PartialOrd` blanket impls (`impl PartialEq<&B> for &A`)
                // peel matching reference depths symmetrically, never asymmetrically
                // (so `&PathBuf == &str` is valid via `PathBuf: PartialEq<str>`, while
                // `PathBuf == &str` is rejected just like rustc).
                for (&lt, &rt) in l_cands.iter().zip(r_cands.iter()).skip(1) {
                    if let Some(m) =
                        sema.find_trait_impl_method_with_trait_args(lt, mname, req_trait, &[rt])
                    {
                        return Some((lt, m));
                    }
                }
            }
            if let Some(m) =
                sema.find_trait_impl_method_with_trait_args(lhs.ty, mname, req_trait, &[lhs.ty])
            {
                return Some((lhs.ty, m));
            }
            if lhs.ty == rhs.ty {
                sema.find_trait_impl_method(lhs.ty, mname, req_trait)
                    .map(|m| (lhs.ty, m))
            } else {
                None
            }
        };
        let (use_negate, found) = if let Some(m) = find_cmp_impl(self.sema, method_name) {
            (false, Some((method_name, m)))
        } else if fallback_eq_negate {
            (true, find_cmp_impl(self.sema, "eq").map(|m| ("eq", m)))
        } else {
            (false, None)
        };
        let Some((
            call_name,
            (impl_self_ty, (impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)),
        )) = found
        else {
            return Ok(None);
        };
        let fid = self.instantiate_trait_method_direct(
            impl_idx,
            impl_subst,
            &fdecl,
            &fattrs,
            fn_mod,
            fn_file,
            impl_self_ty,
            call_name,
            span,
        )?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        let adapt_cmp_arg =
            |this: &mut Self, expr: HirExpr, param_ty: TypeId| -> Result<HirExpr, RustError> {
                if expr.ty == param_ty {
                    return Ok(expr);
                }
                if let TypeKind::Ref { inner, .. } = this.sema.types.get(param_ty).clone() {
                    if inner == expr.ty {
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(expr),
                            },
                            ty: param_ty,
                            span,
                        });
                    }
                    if matches!(expr.kind, HirExprKind::IntLit(_))
                        && expr.ty == TY_I32
                        && this.sema.types.is_int(inner)
                    {
                        let lit = HirExpr {
                            kind: expr.kind,
                            ty: inner,
                            span: expr.span,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(lit),
                            },
                            ty: param_ty,
                            span,
                        });
                    }
                    if matches!(expr.kind, HirExprKind::FloatLit(_))
                        && expr.ty == TY_F64
                        && this.sema.types.is_float(inner)
                    {
                        let lit = HirExpr {
                            kind: expr.kind,
                            ty: inner,
                            span: expr.span,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(lit),
                            },
                            ty: param_ty,
                            span,
                        });
                    }
                }
                let mut cur_ty = expr.ty;
                let mut deref_steps = 0usize;
                for step in 1..=3 {
                    if let TypeKind::Ref { inner, .. } = *this.sema.types.get(cur_ty) {
                        cur_ty = inner;
                        if cur_ty == param_ty
                            || (matches!(
                                this.sema.types.get(param_ty),
                                TypeKind::Ref { mutable: false, inner: pi }
                                    if matches!(
                                        this.sema.types.get(cur_ty),
                                        TypeKind::Ref { mutable: true, inner: ci } if ci == pi
                                    )
                            ))
                        {
                            deref_steps = step;
                            break;
                        }
                    } else {
                        break;
                    }
                }
                if deref_steps > 0 {
                    let mut cur_e = expr;
                    for _ in 0..deref_steps {
                        let TypeKind::Ref { inner, .. } = *this.sema.types.get(cur_e.ty) else {
                            break;
                        };
                        cur_e = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(cur_e),
                            },
                            ty: inner,
                            span,
                        };
                    }
                    return if cur_e.ty == param_ty {
                        Ok(cur_e)
                    } else {
                        this.coerce_expr(cur_e, param_ty)
                    };
                }
                this.coerce_expr(expr, param_ty)
            };
        let l_arg = if let Some(&pt) = sig.params.first() {
            adapt_cmp_arg(self, lhs, pt)?
        } else {
            lhs
        };
        let r_arg = if let Some(&pt) = sig.params.get(1) {
            adapt_cmp_arg(self, rhs, pt)?
        } else {
            rhs
        };
        let call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![l_arg, r_arg],
            },
            ty: sig.ret,
            span,
        };
        if use_negate {
            Ok(Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(call),
                },
                ty: TY_BOOL,
                span,
            }))
        } else {
            Ok(Some(call))
        }
    }

    pub(super) fn try_dispatch_unary_op_trait(
        &mut self,
        operand: HirExpr,
        trait_name: &str,
        method_name: &str,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let req_trait = self.resolve_core_ops_trait(trait_name);
        let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .sema
            .find_trait_impl_method(operand.ty, method_name, req_trait)
        else {
            return Ok(None);
        };
        let fid = self.instantiate_trait_method_direct(
            impl_idx,
            impl_subst,
            &fdecl,
            &fattrs,
            fn_mod,
            fn_file,
            operand.ty,
            method_name,
            span,
        )?;
        let ret = self.sema.fn_sigs[fid.0 as usize].ret;
        Ok(Some(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![operand],
            },
            ty: ret,
            span,
        }))
    }

    fn try_dispatch_binary_op_trait(
        &mut self,
        op: BinOpKind,
        lhs: HirExpr,
        rhs: HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let Some((trait_name, method_name)) = (match op {
            BinOpKind::Add => Some(("Add", "add")),
            BinOpKind::Sub => Some(("Sub", "sub")),
            BinOpKind::Mul => Some(("Mul", "mul")),
            BinOpKind::Div => Some(("Div", "div")),
            BinOpKind::Rem => Some(("Rem", "rem")),
            BinOpKind::BitAnd => Some(("BitAnd", "bitand")),
            BinOpKind::BitOr => Some(("BitOr", "bitor")),
            BinOpKind::BitXor => Some(("BitXor", "bitxor")),
            BinOpKind::Shl => Some(("Shl", "shl")),
            BinOpKind::Shr => Some(("Shr", "shr")),
            _ => None,
        }) else {
            return Ok(None);
        };
        let req_trait = self.resolve_core_ops_trait(trait_name);
        let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .sema
            .find_trait_impl_method_with_trait_args(lhs.ty, method_name, req_trait, &[rhs.ty])
            .or_else(|| {
                self.sema
                    .find_trait_impl_method(lhs.ty, method_name, req_trait)
            })
        else {
            return Ok(None);
        };
        let fid = self.instantiate_trait_method_direct(
            impl_idx,
            impl_subst,
            &fdecl,
            &fattrs,
            fn_mod,
            fn_file,
            lhs.ty,
            method_name,
            span,
        )?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        let rhs_c = if let Some(&pt) = sig.params.get(1) {
            self.coerce_expr(rhs, pt)?
        } else {
            rhs
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![lhs, rhs_c],
            },
            ty: sig.ret,
            span,
        }))
    }

    pub(super) fn try_dispatch_compound_assign_trait(
        &mut self,
        op: BinOpKind,
        lhs: HirExpr,
        rhs: HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let Some((trait_name, method_name)) = (match op {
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
        }) else {
            return Ok(None);
        };
        let req_trait = self.resolve_core_ops_trait(trait_name);
        let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .sema
            .find_trait_impl_method_with_trait_args(lhs.ty, method_name, req_trait, &[rhs.ty])
            .or_else(|| {
                self.sema
                    .find_trait_impl_method(lhs.ty, method_name, req_trait)
            })
        else {
            return Ok(None);
        };
        let fid = self.instantiate_trait_method_direct(
            impl_idx,
            impl_subst,
            &fdecl,
            &fattrs,
            fn_mod,
            fn_file,
            lhs.ty,
            method_name,
            span,
        )?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        let ref_ty = self.sema.types.intern_ref(true, lhs.ty);
        let lhs_ref = HirExpr {
            kind: HirExprKind::Unary {
                op: UnaryOp::AddrOfMut,
                expr: Box::new(lhs),
            },
            ty: ref_ty,
            span,
        };
        let rhs_c = if let Some(&pt) = sig.params.get(1) {
            self.coerce_expr(rhs, pt)?
        } else {
            rhs
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![lhs_ref, rhs_c],
            },
            ty: sig.ret,
            span,
        }))
    }

    pub(super) fn normalize_eq_operands(
        &mut self,
        mut hl: HirExpr,
        mut hr: HirExpr,
        span: Span,
    ) -> Result<(HirExpr, HirExpr), RustError> {
        if hl.ty == hr.ty {
            if hl.ty == TY_STR {
                let wrap = |e: HirExpr| HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: Box::new(e),
                    },
                    ty: TY_STR_REF,
                    span,
                };
                return Ok((wrap(hl), wrap(hr)));
            }
            if matches!(self.sema.types.get(hl.ty), TypeKind::Slice(_)) {
                let ref_ty = self.sema.types.intern_ref(false, hl.ty);
                let wrap = |e: HirExpr| HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: Box::new(e),
                    },
                    ty: ref_ty,
                    span,
                };
                return Ok((wrap(hl), wrap(hr)));
            }
            return Ok((hl, hr));
        }
        if (hl.ty == TY_STR && self.sema.types.is_str_ref(hr.ty))
            || (hr.ty == TY_STR && self.sema.types.is_str_ref(hl.ty))
        {
            let ref_if_str = |e: HirExpr| -> HirExpr {
                if e.ty == TY_STR {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: Box::new(e),
                        },
                        ty: TY_STR_REF,
                        span,
                    }
                } else {
                    e
                }
            };
            return Ok((ref_if_str(hl), ref_if_str(hr)));
        }
        // Unwrap `&String` / `String` compared against `&str` / `&&str`.
        let l_is_str_like = self.sema.is_string_ty(hl.ty)
            || matches!(self.sema.types.get(hl.ty), TypeKind::Ref { inner, .. } if self.sema.is_string_ty(*inner));
        let r_is_str_like = self.sema.is_string_ty(hr.ty)
            || matches!(self.sema.types.get(hr.ty), TypeKind::Ref { inner, .. } if self.sema.is_string_ty(*inner));
        let l_is_str_ref = self.sema.types.is_str_ref(hl.ty)
            || matches!(self.sema.types.get(hl.ty), TypeKind::Ref { inner, .. } if self.sema.types.is_str_ref(*inner));
        let r_is_str_ref = self.sema.types.is_str_ref(hr.ty)
            || matches!(self.sema.types.get(hr.ty), TypeKind::Ref { inner, .. } if self.sema.types.is_str_ref(*inner));
        if (l_is_str_like && r_is_str_ref)
            || (r_is_str_like && l_is_str_ref)
            || (l_is_str_like && r_is_str_like)
        {
            let to_str_ref = |this: &mut Self, e: HirExpr| -> HirExpr {
                if this.sema.types.is_str_ref(e.ty) {
                    return e;
                }
                if this.sema.is_string_ty(e.ty) {
                    return this.make_string_str_expr(e, span);
                }
                if let TypeKind::Ref { inner, .. } = this.sema.types.get(e.ty).clone() {
                    if this.sema.is_string_ty(inner) {
                        let d = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(e),
                            },
                            ty: inner,
                            span,
                        };
                        return this.make_string_str_expr(d, span);
                    }
                    if this.sema.types.is_str_ref(inner) {
                        return HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(e),
                            },
                            ty: inner,
                            span,
                        };
                    }
                }
                e
            };
            hl = to_str_ref(self, hl);
            hr = to_str_ref(self, hr);
            return Ok((hl, hr));
        }

        // `Vec<T>` compared against `&[T]` / `[T; N]` / `&[T; N]` / `&Vec<T>`.
        let vec_elem = |this: &Self, t: TypeId| -> Option<TypeId> {
            this.sema.vec_elem_ty(t).or_else(|| {
                if let TypeKind::Ref { inner, .. } = this.sema.types.get(t) {
                    this.sema.vec_elem_ty(*inner)
                } else {
                    None
                }
            })
        };
        if let Some(elem) = vec_elem(self, hl.ty).or_else(|| vec_elem(self, hr.ty)) {
            let sl_ty = self.sema.types.intern_slice(elem);
            let sl_ref = self.sema.types.intern_ref(false, sl_ty);
            let to_slice = |this: &mut Self, e: HirExpr| -> Result<HirExpr, RustError> {
                if this.sema.vec_elem_ty(e.ty) == Some(elem) {
                    return Ok(this.make_vec_slice_expr(e, elem, false, span));
                }
                if let TypeKind::Ref { inner, .. } = this.sema.types.get(e.ty).clone()
                    && this.sema.vec_elem_ty(inner) == Some(elem)
                {
                    let d = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(e),
                        },
                        ty: inner,
                        span,
                    };
                    return Ok(this.make_vec_slice_expr(d, elem, false, span));
                }
                if let TypeKind::Array { elem: ae, len } = this.sema.types.get(e.ty).clone()
                    && ae == elem
                {
                    let aref = this.sema.types.intern_ref(false, e.ty);
                    let arr_ref = this.make_ref_expr(e, false, aref, span);
                    return Ok(HirExpr {
                        kind: HirExprKind::ArrayToSlice {
                            array_ptr: Box::new(arr_ref),
                            len,
                        },
                        ty: sl_ref,
                        span,
                    });
                }
                this.coerce_expr(e, sl_ref)
            };
            if let (Ok(cl), Ok(cr)) = (to_slice(self, hl.clone()), to_slice(self, hr.clone())) {
                return Ok((cl, cr));
            }
        }

        // `Box<T>` compared against `Box<T>` already has `hl.ty == hr.ty`; deref `&Box<T>` if needed.
        if let Ok(cr) = self.coerce_expr(hr.clone(), hl.ty) {
            return Ok((hl, cr));
        }
        if let Ok(cl) = self.coerce_expr(hl.clone(), hr.ty) {
            return Ok((cl, hr));
        }
        let hr = self.coerce_expr(hr, hl.ty)?;
        Ok((hl, hr))
    }

    pub(super) fn check_assign_mutability(
        &mut self,
        hl: &HirExpr,
        is_compound: bool,
        span: Span,
    ) -> Result<(), RustError> {
        if !is_compound && let HirExprKind::Local(lid) = hl.kind {
            let loc = &self.locals[lid.0 as usize];
            if loc.is_mut {
                return Ok(());
            }
            if self.uninit_locals.remove(&lid) {
                return Ok(());
            }
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("cannot assign twice to immutable variable `{}`", loc.name),
            ));
        }
        self.validate_mut_place(hl, false, span)
    }

    pub(super) fn validate_mut_place(
        &self,
        expr: &HirExpr,
        for_borrow: bool,
        span: Span,
    ) -> Result<(), RustError> {
        let action = if for_borrow { "borrow" } else { "assign to" };
        let as_mut = if for_borrow { " as mutable" } else { "" };
        match &expr.kind {
            HirExprKind::Local(lid) => {
                let loc = &self.locals[lid.0 as usize];
                if loc.is_mut {
                    Ok(())
                } else if for_borrow && self.uninit_locals.contains(lid) {
                    Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "cannot borrow `{}` as mutable, as it is not declared as mutable",
                            loc.name
                        ),
                    ))
                } else {
                    Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("cannot {action} immutable variable `{}`{as_mut}", loc.name),
                    ))
                }
            }
            HirExprKind::Global(gid) => {
                let g = &self.sema.globals[gid.0 as usize];
                if g.is_mut {
                    Ok(())
                } else {
                    Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("cannot {action} immutable static item `{}`{as_mut}", g.name),
                    ))
                }
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                // Closure captured-by-ref variable: `*(__env.cap)` where outer var was immutable.
                if let HirExprKind::Field {
                    base, field_idx, ..
                } = &inner.kind
                    && let Some(ce) = &self.captured_env
                {
                    let is_env_base = match &base.kind {
                        HirExprKind::Local(l) => *l == ce.env_local,
                        HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: b2,
                        } => matches!(b2.kind, HirExprKind::Local(l) if l == ce.env_local),
                        _ => false,
                    };
                    if is_env_base
                        && let Some((cname, cv)) = ce
                            .vars
                            .iter()
                            .find(|(_, cv)| cv.field_idx == *field_idx)
                            .map(|(k, cv)| (k.as_str(), cv))
                            .or_else(|| {
                                ce.field_vars
                                    .iter()
                                    .find(|(_, cv)| cv.field_idx == *field_idx)
                                    .map(|((v, _), cv)| (v.as_str(), cv))
                            })
                        && cv.by_ref
                        && !cv.is_mut_binding
                    {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot {action} immutable captured variable `{cname}`{as_mut}"
                            ),
                        ));
                    }
                }
                if let HirExprKind::Field {
                    base, field_idx: 0, ..
                } = &inner.kind
                    && self.sema.box_inner_ty(base.ty).is_some()
                {
                    return self.validate_mut_place(base, for_borrow, span);
                }
                if let HirExprKind::CallDirect { callee, args } = &inner.kind
                    && let Some(sig) = self.sema.fn_sigs.get(callee.0 as usize)
                    && matches!(sig.name.as_str(), "deref_mut" | "index_mut")
                    && let Some(arg0) = args.first()
                {
                    if let HirExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: recv,
                    } = &arg0.kind
                    {
                        return self.validate_mut_place(recv, for_borrow, span);
                    }
                    return Ok(());
                }
                match self.sema.types.get(inner.ty) {
                    TypeKind::Ref { mutable: true, .. } | TypeKind::Ptr { mutable: true, .. } => {
                        Ok(())
                    }
                    TypeKind::Ref { mutable: false, .. } | TypeKind::Ptr { mutable: false, .. } => {
                        Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot {action} data behind a `&` reference or `*const` pointer{as_mut}"
                            ),
                        ))
                    }
                    _ => self.validate_mut_place(inner, for_borrow, span),
                }
            }
            HirExprKind::Field {
                base, field_idx, ..
            } => {
                if let Some(ce) = &self.captured_env {
                    let is_env_base = match &base.kind {
                        HirExprKind::Local(l) => *l == ce.env_local,
                        HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: b2,
                        } => matches!(b2.kind, HirExprKind::Local(l) if l == ce.env_local),
                        _ => false,
                    };
                    if is_env_base
                        && let Some((cname, cv)) = ce
                            .vars
                            .iter()
                            .find(|(_, cv)| cv.field_idx == *field_idx)
                            .map(|(k, cv)| (k.as_str(), cv))
                            .or_else(|| {
                                ce.field_vars
                                    .iter()
                                    .find(|(_, cv)| cv.field_idx == *field_idx)
                                    .map(|((v, _), cv)| (v.as_str(), cv))
                            })
                        && !cv.by_ref
                        && !cv.is_mut_binding
                    {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot {action} immutable captured variable `{cname}`{as_mut}"
                            ),
                        ));
                    }
                }
                match self.sema.types.get(base.ty) {
                    TypeKind::Ref { mutable: true, .. } | TypeKind::Ptr { mutable: true, .. } => {
                        Ok(())
                    }
                    TypeKind::Ref { mutable: false, .. } | TypeKind::Ptr { mutable: false, .. } => {
                        Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot {action} data behind a `&` reference or `*const` pointer{as_mut}"
                            ),
                        ))
                    }
                    _ => self.validate_mut_place(base, for_borrow, span),
                }
            }
            HirExprKind::UnionField { base, .. } | HirExprKind::Index { base, .. } => {
                match self.sema.types.get(base.ty) {
                    TypeKind::Ref { mutable: true, .. } | TypeKind::Ptr { mutable: true, .. } => {
                        Ok(())
                    }
                    TypeKind::Ref { mutable: false, .. } | TypeKind::Ptr { mutable: false, .. } => {
                        Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot {action} data behind a `&` reference or `*const` pointer{as_mut}"
                            ),
                        ))
                    }
                    _ => self.validate_mut_place(base, for_borrow, span),
                }
            }
            // Any other expression is a value, and borrowing it borrows a temporary.
            _ => Ok(()),
        }
    }

    pub(super) fn hir_place_is_mutable(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Field { base, .. }
            | HirExprKind::UnionField { base, .. }
            | HirExprKind::Index { base, .. } => self.hir_place_is_mutable(base),
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                if let HirExprKind::CallDirect { callee, args } = &inner.kind
                    && let Some(arg0) = args.first()
                    && self.sema.fn_sigs.get(callee.0 as usize).is_some_and(|sig| {
                        matches!(sig.name.as_str(), "deref" | "index" | "as_slice" | "as_str")
                    })
                {
                    return match &arg0.kind {
                        HirExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: recv,
                        } => self.hir_place_is_mutable(recv),
                        _ => self.hir_place_is_mutable(arg0),
                    };
                }
                match self.sema.types.get(inner.ty) {
                    TypeKind::Ref { mutable, .. } | TypeKind::Ptr { mutable, .. } => *mutable,
                    _ => self.hir_place_is_mutable(inner),
                }
            }
            HirExprKind::CallDirect { callee, args } => {
                if let Some(arg0) = args.first()
                    && self.sema.fn_sigs.get(callee.0 as usize).is_some_and(|sig| {
                        matches!(sig.name.as_str(), "deref" | "index" | "as_slice" | "as_str")
                    })
                {
                    return match &arg0.kind {
                        HirExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: recv,
                        } => self.hir_place_is_mutable(recv),
                        _ => self.hir_place_is_mutable(arg0),
                    };
                }
                true
            }
            _ => true,
        }
    }

    pub(super) fn check_mut_place_expr(&mut self, lhs: &Expr) -> Result<HirExpr, RustError> {
        if let ExprKind::Field { base, field } = &lhs.kind {
            if let ExprKind::Path { segs, args: __pa } = &base.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(fname) = super::super::closures::field_name_key(field)
                && self.lookup_local(&segs[0]).is_none()
                && let Some(cap) = self.emit_captured_field_access(&segs[0], &fname, lhs.span)
            {
                return Ok(cap);
            }
            let hb = self.check_mut_place_expr(base)?;
            return self.check_field_on_hir(hb, base.span, field, true, lhs.span);
        }
        if let ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: sub,
        } = &lhs.kind
        {
            let hsub = if matches!(
                sub.kind,
                ExprKind::Index { .. }
                    | ExprKind::Field { .. }
                    | ExprKind::Unary {
                        op: UnaryOp::Deref,
                        ..
                    }
            ) {
                self.check_mut_place_expr(sub)?
            } else {
                self.check_expr(sub, None)?
            };
            if self.sema.box_inner_ty(hsub.ty).is_none()
                && self.sema.rc_inner_ty(hsub.ty).is_none()
                && self.sema.types.deref_inner(hsub.ty).is_none()
                && let Some((dref_call, target_ty)) =
                    self.try_call_deref_trait(hsub.clone(), true, lhs.span)?
            {
                return Ok(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(dref_call),
                    },
                    ty: target_ty,
                    span: lhs.span,
                });
            }
            if let Some(box_in) = self.sema.box_inner_ty(hsub.ty) {
                let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(hsub),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: ptr_ty,
                    span: lhs.span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(ptr_expr),
                    },
                    ty: box_in,
                    span: lhs.span,
                });
            }
            if let Some(pointee) = self.sema.types.deref_inner(hsub.ty) {
                return Ok(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hsub),
                    },
                    ty: pointee,
                    span: lhs.span,
                });
            }
        }
        if let ExprKind::Index { base, index } = &lhs.kind
            && let ExprKind::Range {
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
                true,
                None,
                lhs.span,
            );
        }
        if let ExprKind::Index { base, index } = &lhs.kind
            && !matches!(index.kind, ExprKind::Range { .. })
        {
            let hb = self.check_mut_place_expr(base)?;
            let allow_mut = self.hir_place_is_mutable(&hb);
            // Check direct `IndexMut`/`Index` impl on custom containers (e.g. `VecCache<T>`
            // implementing both `Deref<Target = [T]>` and `IndexMut<usize>`) before auto-deref.
            let raw_base_ty = self.sema.types.deref_inner(hb.ty).unwrap_or(hb.ty);
            let is_builtin_indexable = self.sema.vec_elem_ty(raw_base_ty).is_some()
                || self.sema.box_inner_ty(raw_base_ty).is_some()
                || matches!(
                    self.sema.types.get(raw_base_ty),
                    TypeKind::Array { .. } | TypeKind::Slice(_) | TypeKind::Str
                );
            if !is_builtin_indexable
                && let Some(idx_tid) = self
                    .sema
                    .core_trait_id("ops", if allow_mut { "IndexMut" } else { "Index" })
                && self
                    .sema
                    .find_trait_impl_method(
                        raw_base_ty,
                        if allow_mut { "index_mut" } else { "index" },
                        Some(idx_tid),
                    )
                    .is_some()
                && let Some(indexed) =
                    self.try_call_index_trait(hb.clone(), index, allow_mut, lhs.span)?
            {
                return Ok(indexed);
            }
            let hb_unw = self.unwrap_indexable_container(hb.clone(), allow_mut, lhs.span);
            let elem_ty = match self.sema.types.get(hb_unw.ty) {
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
            let custom_idx = elem_ty.is_none()
                || self
                    .quick_infer_expr_ty(index)
                    .is_some_and(|it| !self.sema.types.is_int(it));
            if custom_idx
                && let Some(indexed) =
                    self.try_call_index_trait(hb.clone(), index, allow_mut, lhs.span)?
            {
                return Ok(indexed);
            }
            if let Some(elem_ty) = elem_ty {
                let hi = self.check_expr(index, Some(TY_USIZE))?;
                if let Some(sliced) =
                    self.try_check_slice_by_range_val(base, &hi, allow_mut, lhs.span)?
                {
                    return Ok(sliced);
                }
                if !self.sema.types.is_int(hi.ty)
                    && let Some(indexed) =
                        self.try_call_index_trait(hb.clone(), index, allow_mut, lhs.span)?
                {
                    return Ok(indexed);
                }
                let hi = self.coerce_expr(hi, TY_USIZE)?;
                return Ok(HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(hb_unw),
                        index: Box::new(hi),
                    },
                    ty: elem_ty,
                    span: lhs.span,
                });
            }
            let deref_recv = if let TypeKind::Ref { inner, .. } = self.sema.types.get(hb.ty).clone()
                && !self.sema.types.is_unsized(inner)
            {
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hb.clone()),
                    },
                    ty: inner,
                    span: lhs.span,
                }
            } else {
                hb.clone()
            };
            if let Some((dref_call, target_ty)) =
                self.try_call_deref_trait(deref_recv, allow_mut, lhs.span)?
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
                        span: lhs.span,
                    });
                }
            }
        }
        self.check_expr(lhs, None)
    }

    pub(super) fn unwrap_indexable_container(
        &mut self,
        mut hb: HirExpr,
        mutable: bool,
        span: Span,
    ) -> HirExpr {
        for _ in 0..8 {
            if matches!(
                self.sema.types.get(hb.ty),
                TypeKind::Slice(_) | TypeKind::Str
            ) {
                let ref_ty = self.sema.types.intern_ref(mutable, hb.ty);
                return HirExpr {
                    kind: HirExprKind::Unary {
                        op: if mutable {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(hb),
                    },
                    ty: ref_ty,
                    span,
                };
            }
            match self.sema.types.get(hb.ty) {
                TypeKind::Array { .. } => return hb,
                TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. }
                    if matches!(
                        self.sema.types.get(*inner),
                        TypeKind::Slice(_) | TypeKind::Array { .. } | TypeKind::Str
                    ) =>
                {
                    return hb;
                }
                _ => {}
            }
            if let TypeKind::Ref {
                mutable: rmut,
                inner,
            } = self.sema.types.get(hb.ty).clone()
                && !self.sema.types.is_unsized(inner)
            {
                let deref_hb = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hb.clone()),
                    },
                    ty: inner,
                    span,
                };
                if self.sema.vec_elem_ty(inner).is_some()
                    || self.sema.is_string_ty(inner)
                    || self.sema.box_inner_ty(inner).is_some()
                    || self.sema.rc_inner_ty(inner).is_some()
                    || matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                {
                    hb = deref_hb;
                    continue;
                }
                if let Ok(Some((dref_call, _))) =
                    self.try_call_deref_trait(deref_hb, mutable && rmut, span)
                {
                    hb = dref_call;
                    continue;
                }
                break;
            }
            if let Some(elem) = self.sema.vec_elem_ty(hb.ty) {
                return self.make_vec_slice_expr(hb, elem, mutable, span);
            }
            if self.sema.is_string_ty(hb.ty) {
                return self.make_string_str_expr(hb, span);
            }
            if let Some(box_in) = self.sema.box_inner_ty(hb.ty) {
                let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                let pexpr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(hb),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: ptr_ty,
                    span,
                };
                let ref_ty = self.sema.types.intern_ref(mutable, box_in);
                hb = HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(pexpr),
                    },
                    ty: ref_ty,
                    span,
                };
                continue;
            }
            if let Some(rc_in) = self.sema.rc_inner_ty(hb.ty) {
                if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                    && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                        self.sema.find_trait_impl_method(hb.ty, "deref", Some(dtid))
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    if let Ok(call) = self.call_generic_fn_or_method(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from("deref"),
                        },
                        fn_mod,
                        fn_file,
                        Some(hb.ty),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        &[],
                        Some((hb.clone(), span)),
                        &[],
                        None,
                        span,
                    ) {
                        hb = call;
                        continue;
                    }
                }
                let _ = rc_in;
            }
            let allow_mut = mutable && self.hir_place_is_mutable(&hb);
            if let Ok(Some((dref_call, _))) = self.try_call_deref_trait(hb.clone(), allow_mut, span)
            {
                hb = dref_call;
                continue;
            }
            if allow_mut
                && let Ok(Some((dref_call, _))) = self.try_call_deref_trait(hb.clone(), false, span)
            {
                hb = dref_call;
                continue;
            }
            break;
        }
        hb
    }

    pub(super) fn try_call_index_trait(
        &mut self,
        recv: HirExpr,
        idx_expr: &Expr,
        mutable: bool,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let mut cur = recv;
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(cur.ty).clone() {
            if self.sema.types.is_unsized(inner) {
                break;
            }
            cur = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(cur),
                },
                ty: inner,
                span,
            };
        }
        let (target_ty, cur_is_unsized_ref) = match self.sema.types.get(cur.ty).clone() {
            TypeKind::Ref { inner, .. } if self.sema.types.is_unsized(inner) => (inner, true),
            _ => (cur.ty, false),
        };
        let (trait_name, method_name, want_mut) = if mutable {
            ("IndexMut", "index_mut", true)
        } else {
            ("Index", "index", false)
        };
        let Some(tid) = self.sema.core_trait_id("ops", trait_name) else {
            return Ok(None);
        };
        let mut prechecked_idx: Option<HirExpr> = None;
        let mut found = None;
        let map_key_ty: Option<TypeId> =
            self.sema
                .mono_type_origin
                .get(&target_ty)
                .and_then(|(gid, margs)| {
                    let gname = self.sema.generic_types[gid.0 as usize].name.as_str();
                    if matches!(gname, "BTreeMap" | "HashMap")
                        && let Some(MonoArg::Type(kt)) = margs.first()
                    {
                        Some(*kt)
                    } else {
                        None
                    }
                });
        let idx_hint = map_key_ty
            .filter(|_| super::ast_util::expr_needs_inference_hint(idx_expr))
            .map(|kt| self.sema.types.intern_ref(false, kt))
            .or_else(|| self.infer_unique_index_key_ty(tid, target_ty))
            .or_else(|| {
                if let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = &idx_expr.kind
                {
                    let rname = match (start.is_some(), end.is_some(), *inclusive) {
                        (true, true, false) => Some("Range"),
                        (true, false, false) => Some("RangeFrom"),
                        (false, true, false) => Some("RangeTo"),
                        (true, true, true) => Some("RangeInclusive"),
                        (false, true, true) => Some("RangeToInclusive"),
                        _ => None,
                    }?;
                    let rgid = self.sema.resolve_generic_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("ops"),
                            String::from(rname),
                        ],
                        self.mod_id,
                    )?;
                    self.sema
                        .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(TY_USIZE)], span)
                        .ok()
                } else {
                    None
                }
            });
        if let Ok(mut ih) = self
            .check_expr(idx_expr, idx_hint)
            .or_else(|_| self.check_expr(idx_expr, None))
        {
            if let Some(kt) = map_key_ty {
                let want_ref = self.sema.types.intern_ref(false, kt);
                while ih.ty != want_ref
                    && let TypeKind::Ref { inner, .. } = self.sema.types.get(ih.ty).clone()
                    && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                {
                    ih = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ih),
                        },
                        ty: inner,
                        span,
                    };
                }
            }
            let it = ih.ty;
            let mut m = self.sema.find_trait_impl_method_with_trait_args(
                target_ty,
                method_name,
                Some(tid),
                &[it],
            );
            if m.is_some() {
                prechecked_idx = Some(ih);
            } else if is_untyped_int_expr(idx_expr)
                && let Ok(ih_u) = self.check_expr(idx_expr, Some(TY_USIZE))
            {
                m = self.sema.find_trait_impl_method_with_trait_args(
                    target_ty,
                    method_name,
                    Some(tid),
                    &[ih_u.ty],
                );
                if m.is_some() {
                    prechecked_idx = Some(ih_u);
                }
            } else if matches!(&idx_expr.kind, ExprKind::Range { .. })
                && let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = &idx_expr.kind
                && let Some(rname) = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => Some("Range"),
                    (true, true, true) => Some("RangeInclusive"),
                    (true, false, false) => Some("RangeFrom"),
                    (false, true, false) => Some("RangeTo"),
                    (false, true, true) => Some("RangeToInclusive"),
                    _ => None,
                }
                && let Some(rgid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from(rname),
                    ],
                    self.mod_id,
                )
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(TY_USIZE)],
                    span,
                )
                && let Ok(ih_u) = self.check_expr(idx_expr, Some(rty))
            {
                m = self.sema.find_trait_impl_method_with_trait_args(
                    target_ty,
                    method_name,
                    Some(tid),
                    &[ih_u.ty],
                );
                if m.is_some() {
                    prechecked_idx = Some(ih_u);
                }
            } else if let ExprKind::Tuple(es) = &idx_expr.kind
                && !es.is_empty()
                && es
                    .iter()
                    .any(|e| is_untyped_int_expr(e) || super::ast_util::is_untyped_float_expr(e))
                && let TypeKind::Tuple(cur_tup) = self.sema.types.get(it).clone()
                && cur_tup.elems.len() == es.len()
            {
                let mut cand_tup: Option<TypeId> = None;
                let mut multi = false;
                for src_ty in self.infer_index_into_tuple_candidates(tid, target_ty, es.len()) {
                    let TypeKind::Tuple(ftup) = self.sema.types.get(src_ty).clone() else {
                        continue;
                    };
                    let compatible = es
                        .iter()
                        .zip(cur_tup.elems.iter().zip(ftup.elems.iter()))
                        .all(|(e, (&cur_e, &cand_e))| {
                            if is_untyped_int_expr(e) {
                                self.sema.types.is_int(cand_e)
                            } else if super::ast_util::is_untyped_float_expr(e) {
                                self.sema.types.is_float(cand_e)
                            } else {
                                cur_e == cand_e
                            }
                        });
                    if compatible {
                        if let Some(prev) = cand_tup {
                            if prev != src_ty {
                                multi = true;
                                break;
                            }
                        } else {
                            cand_tup = Some(src_ty);
                        }
                    }
                }
                if !multi
                    && let Some(tup_ty) = cand_tup
                    && let Ok(ih_u) = self.check_expr(idx_expr, Some(tup_ty))
                {
                    m = self.sema.find_trait_impl_method_with_trait_args(
                        target_ty,
                        method_name,
                        Some(tid),
                        &[ih_u.ty],
                    );
                    if m.is_some() {
                        prechecked_idx = Some(ih_u);
                    }
                }
            }
            found = m;
        }
        if found.is_none() {
            found = self
                .sema
                .find_trait_impl_method(target_ty, method_name, Some(tid))
                .filter(|(impl_idx, impl_subst, ..)| {
                    self.sema.trait_impls[*impl_idx]
                        .block
                        .generics
                        .iter()
                        .all(|gp| match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                impl_subst.types.contains_key(name)
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                impl_subst.consts.contains_key(name)
                            }
                        })
                });
        }
        let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found else {
            // Try derefing slice-backed containers (e.g. `Vec<T>` -> `[T]` for `impl Index<PatternID> for [T]`).
            let unwrapped = self.unwrap_indexable_container(cur.clone(), mutable, span);
            if unwrapped.ty != cur.ty
                && let Some(res) = self.try_call_index_trait(unwrapped, idx_expr, mutable, span)?
            {
                return Ok(Some(res));
            }
            // Try unsizing `[T; N]` to `&[T]` / `&mut [T]` for `impl Index<CustomIdx> for [T]`.
            if let TypeKind::Array { elem, .. } = self.sema.types.get(cur.ty).clone() {
                let slice_ty = self.sema.types.intern_slice(elem);
                let arr_ref_ty = self.sema.types.intern_ref(mutable, cur.ty);
                let slice_ref_ty = self.sema.types.intern_ref(mutable, slice_ty);
                let cur_ref = HirExpr {
                    kind: HirExprKind::Unary {
                        op: if mutable {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(cur.clone()),
                    },
                    ty: arr_ref_ty,
                    span,
                };
                if let Ok(slice_ref) = self.coerce_expr(cur_ref, slice_ref_ty)
                    && let Some(res) =
                        self.try_call_index_trait(slice_ref, idx_expr, mutable, span)?
                {
                    return Ok(Some(res));
                }
            }
            if mutable {
                return self.try_call_index_trait(cur, idx_expr, false, span);
            }
            return Ok(None);
        };
        let fid = self.instantiate_trait_method_direct(
            impl_idx,
            impl_subst,
            &fdecl,
            &fattrs,
            fn_mod,
            fn_file,
            target_ty,
            method_name,
            span,
        )?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        if sig.params.len() != 2 {
            return Ok(None);
        }
        let self_ref = if cur_is_unsized_ref {
            self.coerce_expr(cur, sig.params[0])?
        } else {
            HirExpr {
                kind: HirExprKind::Unary {
                    op: if want_mut {
                        UnaryOp::AddrOfMut
                    } else {
                        UnaryOp::AddrOf
                    },
                    expr: Box::new(cur),
                },
                ty: sig.params[0],
                span,
            }
        };
        let idx_hir = match prechecked_idx {
            Some(ih) => ih,
            None => self.check_expr(idx_expr, Some(sig.params[1]))?,
        };
        let idx_arg = self.coerce_expr(idx_hir, sig.params[1])?;
        let call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![self_ref, idx_arg],
            },
            ty: sig.ret,
            span,
        };
        let Some(out_ty) = self.sema.types.deref_inner(sig.ret) else {
            return Ok(None);
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: Box::new(call),
            },
            ty: out_ty,
            span,
        }))
    }

    pub(in crate::rust::sema) fn try_deref_smart_ptr_value(
        &mut self,
        hb: HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        if let Some(box_in) = self.sema.box_inner_ty(hb.ty)
            && !self.sema.types.is_unsized(box_in)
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
                span,
            };
            return Ok(Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(ptr_expr),
                },
                ty: box_in,
                span,
            }));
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
            return Ok(Some(HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(deref_box),
                    field_idx: val_idx,
                    offset: val_field.offset,
                    is_packed: false,
                },
                ty: rc_in,
                span,
            }));
        }
        if let Some((dref_call, target_ty)) = self.try_call_deref_trait(hb, false, span)?
            && !self.sema.types.is_unsized(target_ty)
        {
            return Ok(Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(dref_call),
                },
                ty: target_ty,
                span,
            }));
        }
        Ok(None)
    }

    pub(super) fn try_call_deref_trait(
        &mut self,
        recv: HirExpr,
        mutable: bool,
        span: Span,
    ) -> Result<Option<(HirExpr, TypeId)>, RustError> {
        let ty = recv.ty;
        let place_mut = self.hir_place_is_mutable(&recv);
        let (target_ty, allow_mut) = match self.sema.types.get(ty).clone() {
            TypeKind::Ref {
                mutable: rmut,
                inner,
            } if self.sema.types.is_unsized(inner)
                && !matches!(
                    self.sema.types.get(inner),
                    TypeKind::Str | TypeKind::Slice(_)
                ) =>
            {
                (inner, mutable && rmut && place_mut)
            }
            _ => {
                if self.sema.types.deref_inner(ty).is_some()
                    || self.sema.box_inner_ty(ty).is_some()
                    || self.sema.rc_inner_ty(ty).is_some()
                    || self.sema.vec_elem_ty(ty).is_some()
                    || self.sema.is_string_ty(ty)
                {
                    return Ok(None);
                }
                (ty, mutable && place_mut)
            }
        };
        if self.deref_active.contains(&target_ty) || self.deref_active.len() >= 8 {
            return Ok(None);
        }
        if matches!(self.sema.types.get(target_ty), TypeKind::DynTrait(_)) {
            let dyn_ref = if self.sema.types.deref_inner(recv.ty) == Some(target_ty) {
                recv.clone()
            } else {
                match &recv.kind {
                    HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } if self.sema.types.deref_inner(inner.ty) == Some(target_ty) => {
                        (**inner).clone()
                    }
                    _ => HirExpr {
                        kind: HirExprKind::Unary {
                            op: if allow_mut {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(recv.clone()),
                        },
                        ty: self.sema.types.intern_ref(allow_mut, target_ty),
                        span,
                    },
                }
            };
            if allow_mut
                && let Some(dmtid) = self.sema.core_trait_id("ops", "DerefMut")
                && let Some(call) = self.try_emit_dyn_method_call(
                    &dyn_ref,
                    dyn_ref.clone(),
                    target_ty,
                    Some(dmtid),
                    "deref_mut",
                    &[],
                    span,
                )?
                && let Some(deref_target) = self.sema.types.deref_inner(call.ty)
            {
                return Ok(Some((call, deref_target)));
            }
            if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                && let Some(call) = self.try_emit_dyn_method_call(
                    &dyn_ref,
                    dyn_ref.clone(),
                    target_ty,
                    Some(dtid),
                    "deref",
                    &[],
                    span,
                )?
                && let Some(deref_target) = self.sema.types.deref_inner(call.ty)
            {
                return Ok(Some((call, deref_target)));
            }
        }
        if allow_mut
            && let Some(dmtid) = self.sema.core_trait_id("ops", "DerefMut")
            && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                .sema
                .find_trait_impl_method(target_ty, "deref_mut", Some(dmtid))
        {
            let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
            self.deref_active.push(target_ty);
            let call_res = self.call_generic_fn_or_method(
                MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from("deref_mut"),
                },
                fn_mod,
                fn_file,
                Some(target_ty),
                &impl_generics,
                Some(&impl_subst),
                &fdecl,
                &fattrs,
                &[],
                Some((recv, span)),
                &[],
                None,
                span,
            );
            self.deref_active.pop();
            let call = call_res?;
            if let Some(deref_target) = self.sema.types.deref_inner(call.ty) {
                return Ok(Some((call, deref_target)));
            }
            return Ok(None);
        }
        if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
            && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                .sema
                .find_trait_impl_method(target_ty, "deref", Some(dtid))
        {
            let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
            self.deref_active.push(target_ty);
            let call_res = self.call_generic_fn_or_method(
                MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from("deref"),
                },
                fn_mod,
                fn_file,
                Some(target_ty),
                &impl_generics,
                Some(&impl_subst),
                &fdecl,
                &fattrs,
                &[],
                Some((recv, span)),
                &[],
                None,
                span,
            );
            self.deref_active.pop();
            let call = call_res?;
            if let Some(deref_target) = self.sema.types.deref_inner(call.ty) {
                return Ok(Some((call, deref_target)));
            }
        }
        Ok(None)
    }

    pub(super) fn try_emit_into_expr(
        &mut self,
        hrecv: &HirExpr,
        stripped_recv: &HirExpr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let exp = match expected {
            Some(e) => e,
            None => {
                let mut bound_target: Option<TypeId> = None;
                let mut bound_ambig = false;
                let into_tid = self.sema.core_trait_id("convert", "Into");
                let from_tid = self.sema.core_trait_id("convert", "From");
                if let Some(itid) = into_tid
                    && let Some(hints) = self.ty_trait_bound_hints.get(&hrecv.ty)
                {
                    for (tid, targs) in hints {
                        if *tid == itid
                            && let Some(&tgt) = targs.first()
                        {
                            if let Some(prev) = bound_target {
                                if prev != tgt {
                                    bound_ambig = true;
                                }
                            } else {
                                bound_target = Some(tgt);
                            }
                        }
                    }
                }
                if bound_target.is_none()
                    && let Some(ftid) = from_tid
                {
                    for (&tgt, hints) in &self.ty_trait_bound_hints {
                        if tgt == hrecv.ty {
                            continue;
                        }
                        for (tid, targs) in hints {
                            if *tid == ftid && targs.first().copied() == Some(hrecv.ty) {
                                if let Some(prev) = bound_target {
                                    if prev != tgt {
                                        bound_ambig = true;
                                    }
                                } else {
                                    bound_target = Some(tgt);
                                }
                            }
                        }
                    }
                }
                if let Some(bt) = bound_target
                    && !bound_ambig
                {
                    bt
                } else {
                    let mut uniq: Option<TypeId> = None;
                    let mut ambiguous = false;
                    if let Some(from_tid) = from_tid {
                        self.sema.sync_trait_impl_index();
                        let from_idxs = self
                            .sema
                            .trait_impls_by_trait
                            .get(&from_tid)
                            .cloned()
                            .unwrap_or_default();
                        for imp_idx in from_idxs {
                            let imp = &self.sema.trait_impls[imp_idx];
                            if !imp.block.generics.is_empty() {
                                continue;
                            }
                            let imp_mod = imp.mod_id;
                            let target_te = imp.block.target.clone();
                            let first_arg = imp
                                .block
                                .trait_path
                                .as_ref()
                                .and_then(|(_, targs)| targs.first())
                                .cloned();
                            let tgt = match imp.resolved_target {
                                Some(t) => t,
                                None => match self.sema.resolve_type(&target_te, imp_mod, None) {
                                    Ok(t) => t,
                                    Err(_) => continue,
                                },
                            };
                            if tgt == hrecv.ty || tgt == stripped_recv.ty {
                                continue;
                            }
                            if let Some(GenericArg::Type(from_te)) = first_arg
                                && let Ok(from_ty) =
                                    self.sema.resolve_type(&from_te, imp_mod, Some(tgt))
                                && (from_ty == hrecv.ty || from_ty == stripped_recv.ty)
                            {
                                if let Some(prev) = uniq {
                                    if prev != tgt {
                                        ambiguous = true;
                                        break;
                                    }
                                } else {
                                    uniq = Some(tgt);
                                }
                            }
                        }
                    }
                    match uniq {
                        Some(t) if !ambiguous => t,
                        _ => return Ok(None),
                    }
                }
            }
        };
        if exp == hrecv.ty {
            return Ok(Some(hrecv.clone()));
        }
        if exp == stripped_recv.ty && !self.sema.type_needs_drop(exp) {
            return Ok(Some(stripped_recv.clone()));
        }
        if self.sema.is_string_ty(exp) && self.sema.types.is_str_ref(stripped_recv.ty) {
            return self.emit_to_string_expr(stripped_recv.clone(), span);
        }
        // Blanket `impl<T, U: From<T>> Into<U> for T`: dispatch to `<exp as From<T>>::from`.
        if let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                .sema
                .find_trait_impl_method_with_trait_args(exp, "from", Some(from_tid), &[hrecv.ty])
                .or_else(|| {
                    if self.sema.type_needs_drop(stripped_recv.ty) && stripped_recv.ty != hrecv.ty {
                        None
                    } else {
                        self.sema.find_trait_impl_method_with_trait_args(
                            exp,
                            "from",
                            Some(from_tid),
                            &[stripped_recv.ty],
                        )
                    }
                })
            && fdecl.params.len() == 1
        {
            let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        if let Some(&tid) = impl_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
            if let Ok(fid) = self.sema.instantiate_mono_fn(
                MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from("from"),
                },
                mono_args,
                fn_mod,
                fn_file,
                Some(exp),
                &fdecl,
                &fattrs,
                impl_subst,
                span,
            ) {
                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                if sig.params.len() == 1 {
                    if let Ok(coerced) = self.coerce_expr(hrecv.clone(), sig.params[0]) {
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: vec![coerced],
                            },
                            ty: sig.ret,
                            span,
                        }));
                    }
                    if let Ok(coerced) = self.coerce_expr(stripped_recv.clone(), sig.params[0]) {
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: vec![coerced],
                            },
                            ty: sig.ret,
                            span,
                        }));
                    }
                }
            }
        }
        Ok(None)
    }

    pub(super) fn infer_index_into_tuple_candidates(
        &mut self,
        tid: TraitId,
        target_ty: TypeId,
        arity: usize,
    ) -> Vec<TypeId> {
        let Some(from_tid) = self.sema.core_trait_id("convert", "From") else {
            return Vec::new();
        };
        self.sema.sync_trait_impl_index();
        let mut into_targets: Vec<TypeId> = Vec::new();
        for imp_idx in self.sema.collect_trait_impl_candidates(tid, target_ty) {
            let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
            let imp_blk = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
            let mut inf_t = alloc::collections::BTreeMap::new();
            let mut inf_c = alloc::collections::BTreeMap::new();
            self.sema.unify_type_expr(
                &imp_blk.target,
                target_ty,
                &imp_blk.generics,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if self.try_resolve_under(&imp_blk.target, imp_mod, None, None, &inf_t, &inf_c)
                != Some(target_ty)
            {
                continue;
            }
            let subst = SubstEnv {
                types: inf_t,
                consts: inf_c,
                ..SubstEnv::default()
            };
            let Some((_, ref imp_targs)) = imp_blk.trait_path else {
                continue;
            };
            let Some(GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    },
                ..
            })) = imp_targs.first()
            else {
                continue;
            };
            if psegs.len() != 1 || !pargs.is_empty() {
                continue;
            }
            let pname = &psegs[0];
            self.sema.push_subst(subst);
            for gp in &imp_blk.generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref()
                    && name == pname
                {
                    for (bp, ba) in trait_bound_args {
                        if bp.last().map(String::as_str) == Some("Into")
                            && let Some(GenericArg::Type(tgt_te)) = ba.first()
                            && let Ok(tgt_ty) =
                                self.sema.resolve_type(tgt_te, imp_mod, Some(target_ty))
                            && !into_targets.contains(&tgt_ty)
                        {
                            into_targets.push(tgt_ty);
                        }
                    }
                }
            }
            for (lhs_te, bp, ba) in &imp_blk.where_trait_bounds {
                if matches!(
                    &lhs_te.kind,
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 1 && args.is_empty() && &segs[0] == pname
                ) && bp.last().map(String::as_str) == Some("Into")
                    && let Some(GenericArg::Type(tgt_te)) = ba.first()
                    && let Ok(tgt_ty) = self.sema.resolve_type(tgt_te, imp_mod, Some(target_ty))
                    && !into_targets.contains(&tgt_ty)
                {
                    into_targets.push(tgt_ty);
                }
            }
            self.sema.pop_subst();
        }
        let mut out: Vec<TypeId> = Vec::new();
        for tgt_ty in into_targets {
            for f_idx in self.sema.collect_trait_impl_candidates(from_tid, tgt_ty) {
                let f_mod = self.sema.trait_impls[f_idx].mod_id;
                let f_blk = alloc::rc::Rc::clone(&self.sema.trait_impls[f_idx].block);
                let Some(f_subst) =
                    self.sema
                        .match_impl_target(&f_blk.generics, &f_blk.target, tgt_ty, f_mod)
                else {
                    continue;
                };
                let Some((_, ref f_targs)) = f_blk.trait_path else {
                    continue;
                };
                let Some(GenericArg::Type(src_te)) = f_targs.first() else {
                    continue;
                };
                self.sema.push_subst(f_subst);
                let src_ty_opt = self.sema.resolve_type(src_te, f_mod, Some(tgt_ty)).ok();
                self.sema.pop_subst();
                let Some(src_ty) = src_ty_opt else {
                    continue;
                };
                if let TypeKind::Tuple(ftup) = self.sema.types.get(src_ty)
                    && ftup.elems.len() == arity
                    && !out.contains(&src_ty)
                {
                    out.push(src_ty);
                }
            }
        }
        out
    }

    pub(super) fn infer_unique_index_key_ty(
        &mut self,
        tid: TraitId,
        target_ty: TypeId,
    ) -> Option<TypeId> {
        self.sema.sync_trait_impl_index();
        let mut unique: Option<TypeId> = None;
        for imp_idx in self.sema.collect_trait_impl_candidates(tid, target_ty) {
            let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
            let imp_blk = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
            let Some(subst) =
                self.sema
                    .match_impl_target(&imp_blk.generics, &imp_blk.target, target_ty, imp_mod)
            else {
                continue;
            };
            let Some((_, ref imp_targs)) = imp_blk.trait_path else {
                continue;
            };
            let Some(GenericArg::Type(idx_te)) = imp_targs.first() else {
                continue;
            };
            self.sema.push_subst(subst);
            let idx_ty_opt = self
                .sema
                .resolve_type(idx_te, imp_mod, Some(target_ty))
                .ok();
            self.sema.pop_subst();
            let idx_ty = idx_ty_opt?;
            if let Some(prev) = unique {
                if prev != idx_ty {
                    return None;
                }
            } else {
                unique = Some(idx_ty);
            }
        }
        unique
    }

    fn infer_cmp_rhs_for_type(
        &mut self,
        lhs_ty: TypeId,
        tid: TraitId,
        rhs: &Expr,
    ) -> Option<TypeId> {
        let want_tuple_len = match &rhs.kind {
            ExprKind::Tuple(es) if !es.is_empty() => Some(es.len()),
            _ => None,
        };
        let want_int = super::ast_util::is_untyped_int_expr(rhs);
        let want_float = super::ast_util::is_untyped_float_expr(rhs);
        self.sema.sync_trait_impl_index();
        let t_impls = self.sema.collect_trait_impl_candidates(tid, lhs_ty);
        let mut uniq_rhs: Option<TypeId> = None;
        for idx in t_impls {
            let imp_ref = &self.sema.trait_impls[idx];
            let imp_mod = imp_ref.mod_id;
            let block = alloc::rc::Rc::clone(&imp_ref.block);
            let Some((_, ref imp_targs)) = block.trait_path else {
                continue;
            };
            let mut inf_t = alloc::collections::BTreeMap::new();
            let mut inf_c = alloc::collections::BTreeMap::new();
            self.sema.unify_type_expr(
                &block.target,
                lhs_ty,
                &block.generics,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if self.try_resolve_under(&block.target, imp_mod, None, None, &inf_t, &inf_c)
                != Some(lhs_ty)
            {
                continue;
            }
            let subst = SubstEnv {
                types: inf_t,
                consts: inf_c,
                ..SubstEnv::default()
            };
            self.sema.push_subst(subst);
            let rhs_ty = if let Some(GenericArg::Type(rte)) = imp_targs.first() {
                self.sema.resolve_type(rte, imp_mod, Some(lhs_ty)).ok()
            } else {
                Some(lhs_ty)
            };
            self.sema.pop_subst();
            let Some(rty) = rhs_ty else {
                continue;
            };
            let matches_shape = if let Some(k) = want_tuple_len {
                matches!(
                    self.sema.types.get(rty),
                    TypeKind::Tuple(tt)
                        if tt.elems.len() == k
                            && tt.elems.iter().all(|&e| self.sema.types.is_int(e))
                )
            } else if want_int {
                self.sema.types.is_int(rty)
            } else if want_float {
                self.sema.types.is_float(rty)
            } else {
                false
            };
            if matches_shape {
                if let Some(prev) = uniq_rhs {
                    if prev != rty {
                        return None;
                    }
                } else {
                    uniq_rhs = Some(rty);
                }
            }
        }
        uniq_rhs
    }

    fn infer_ops_rhs_for_type(
        &mut self,
        lhs_ty: TypeId,
        tid: TraitId,
        tname: &str,
        want_int_opt: Option<bool>,
        rhs_ret_gid: Option<GenericTypeId>,
        depth: u8,
    ) -> Option<TypeId> {
        if depth >= 3 {
            return None;
        }
        let mut uniq_rhs: Option<TypeId> = None;
        let mut multi = false;
        self.sema.sync_trait_impl_index();
        let t_impls = self.sema.collect_trait_impl_candidates(tid, lhs_ty);
        if t_impls.is_empty() {
            return None;
        }
        for idx in t_impls {
            let imp_ref = &self.sema.trait_impls[idx];
            let imp_mod = imp_ref.mod_id;
            let block = alloc::rc::Rc::clone(&imp_ref.block);
            let Some((_, ref imp_targs)) = block.trait_path else {
                continue;
            };
            let mut inf_t = alloc::collections::BTreeMap::new();
            let mut inf_c = alloc::collections::BTreeMap::new();
            self.sema.unify_type_expr(
                &block.target,
                lhs_ty,
                &block.generics,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if self.try_resolve_under(&block.target, imp_mod, None, None, &inf_t, &inf_c)
                != Some(lhs_ty)
            {
                continue;
            }
            let subst = SubstEnv {
                types: inf_t.clone(),
                consts: inf_c,
                ..SubstEnv::default()
            };
            self.sema.push_subst(subst);
            let mut rhs_ty = if let Some(GenericArg::Type(rte)) = imp_targs.first() {
                self.sema.resolve_type(rte, imp_mod, Some(lhs_ty)).ok()
            } else {
                Some(lhs_ty)
            };
            let mut recurse_lhs: Option<TypeId> = None;
            if rhs_ty.is_none()
                && let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pa },
                    ..
                })) = imp_targs.first()
                && segs.len() == 1
                && pa.is_empty()
            {
                let rparam = segs[0].as_str();
                if let Some(GenericParam::Type(__tp)) = block
                    .generics
                    .iter()
                    .find(|gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == rparam })) && let TypeGenericParam {
                    trait_bound_args, ..
                } = __tp.as_ref()
                {
                    for (bp, bargs) in trait_bound_args {
                        if bp.last().map(String::as_str) == Some("Into")
                            && let Some(GenericArg::Type(into_te)) = bargs.first()
                            && let Ok(into_ty) =
                                self.sema.resolve_type(into_te, imp_mod, Some(lhs_ty))
                        {
                            rhs_ty = Some(into_ty);
                            break;
                        }
                    }
                }
                if rhs_ty.is_none() {
                    for gp in &block.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
                            && let Some(&inner_lhs) = inf_t.get(name)
                        {
                            for (bp, bargs) in trait_bound_args {
                                if bp.last().map(String::as_str) == Some(tname)
                                    && matches!(
                                        bargs.first(),
                                        Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Path { segs: asg, args: aa },
                                            ..
                                        })) if asg.len() == 1 && aa.is_empty() && asg[0] == rparam
                                    )
                                {
                                    if self.sema.types.is_numeric(inner_lhs) {
                                        rhs_ty = Some(inner_lhs);
                                    } else if inner_lhs != lhs_ty {
                                        recurse_lhs = Some(inner_lhs);
                                    }
                                    break;
                                }
                            }
                            if rhs_ty.is_some() || recurse_lhs.is_some() {
                                break;
                            }
                        }
                    }
                }
                if rhs_ty.is_none() && recurse_lhs.is_none() {
                    for (w_lhs, w_bp, w_bargs) in &block.where_trait_bounds {
                        if w_bp.last().map(String::as_str) == Some("Into")
                            && matches!(
                                &w_lhs.kind,
                                TypeExprKind::Path { segs: ws, args: wa }
                                    if ws.len() == 1 && wa.is_empty() && ws[0] == rparam
                            )
                            && let Some(GenericArg::Type(into_te)) = w_bargs.first()
                            && let Ok(into_ty) =
                                self.sema.resolve_type(into_te, imp_mod, Some(lhs_ty))
                        {
                            rhs_ty = Some(into_ty);
                            break;
                        }
                        if w_bp.last().map(String::as_str) == Some(tname)
                            && matches!(
                                w_bargs.first(),
                                Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: asg, args: aa },
                                    ..
                                })) if asg.len() == 1 && aa.is_empty() && asg[0] == rparam
                            )
                            && let Ok(inner_lhs) =
                                self.sema.resolve_type(w_lhs, imp_mod, Some(lhs_ty))
                        {
                            if self.sema.types.is_numeric(inner_lhs) {
                                rhs_ty = Some(inner_lhs);
                            } else if inner_lhs != lhs_ty {
                                recurse_lhs = Some(inner_lhs);
                            }
                            break;
                        }
                    }
                }
            }
            self.sema.pop_subst();
            if rhs_ty.is_none()
                && let Some(sub_lhs) = recurse_lhs
            {
                rhs_ty = self.infer_ops_rhs_for_type(
                    sub_lhs,
                    tid,
                    tname,
                    want_int_opt,
                    rhs_ret_gid,
                    depth + 1,
                );
            }
            let kind_ok = rhs_ty.is_some_and(|rt| {
                let num_ok = match want_int_opt {
                    Some(true) => self.sema.types.is_int(rt),
                    Some(false) => self.sema.types.is_float(rt),
                    None => true,
                };
                let gid_ok = rhs_ret_gid.is_none_or(|rg| {
                    self.sema
                        .mono_type_origin
                        .get(&rt)
                        .map(|(g, _)| self.unwrap_generic_type_alias(*g))
                        == Some(rg)
                });
                num_ok && gid_ok
            });
            if let Some(rt) = rhs_ty
                && kind_ok
            {
                if uniq_rhs.is_some_and(|u| u != rt) {
                    multi = true;
                    break;
                }
                uniq_rhs = Some(rt);
            }
        }
        (!multi).then_some(uniq_rhs).flatten()
    }
}
