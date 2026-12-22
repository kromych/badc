//! Control-flow expressions: `if`, `if let`, `loop`, `while`, `while let`, and `return`.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_if_expr(
        &mut self,
        cond: &Expr,
        then_blk: &Block,
        else_expr: Option<&Expr>,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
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
                expr_contains_let(cond).then_some(cond),
                then_blk,
                ee,
                &[],
                span,
            )
        {
            expected = Some(inferred_if_ty);
        }
        if expected.is_none()
            && let Some(ee) = else_expr
            && let Some((ht, he, res_ty)) = self.try_check_either_branches(then_blk, ee, span)?
        {
            return Ok(HirExpr {
                kind: HirExprKind::If {
                    cond: Box::new(hc),
                    then_blk: Box::new(ht),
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
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                        )
            )
        });
        let expr_all_branches_need_hint_rec = |this: &Self, e: &Expr| -> bool {
            fn go(this: &BodyChecker<'_>, e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Block { block, .. } => {
                        let Some(t) = block.tail.as_deref() else {
                            return false;
                        };
                        if go(this, t) {
                            return true;
                        }
                        if let ExprKind::Path { segs, args: __pa } = &t.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                        {
                            for st in block.stmts.iter().rev() {
                                if let StmtKind::Let(__ls) = &st.kind
                                    && let LetStmt {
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
                                    } = __ls.as_ref()
                                    && name == &segs[0]
                                {
                                    return go(this, ie);
                                }
                            }
                        }
                        false
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        then_blk.tail.as_deref().is_some_and(|t| go(this, t))
                            && else_expr.as_deref().is_none_or(|ee| go(this, ee))
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        then_blk.tail.as_deref().is_some_and(|t| go(this, t))
                            && else_expr.as_deref().is_none_or(|ee| go(this, ee))
                    }
                    ExprKind::StructLit(__sl)
                        if let StructLitExpr { path, ty_args, .. } = __sl.as_ref()
                            && ty_args.is_empty() =>
                    {
                        this.sema
                            .resolve_generic_enum_variant_path(path, this.mod_id)
                            .is_some()
                            || this
                                .sema
                                .resolve_generic_type_path(path, this.mod_id)
                                .is_some()
                    }
                    _ => expr_needs_inference_hint(e),
                }
            }
            go(this, e)
        };
        let then_all_need_hint = then_blk
            .tail
            .as_deref()
            .is_some_and(|t| expr_all_branches_need_hint_rec(self, t));
        let else_all_need_hint =
            else_expr.is_some_and(|ee| expr_all_branches_need_hint_rec(self, ee));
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
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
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
                        ExprKind::StructLit(__sl)
                            if { let StructLitExpr { fields, .. } = __sl.as_ref(); !fields.is_empty()
                                && fields.iter().any(|(_, fe)| is_untyped_float_expr(fe)) })
            };
            es.iter().any(|e| {
                expr_has_untyped_float(e)
                    || (matches!(&e.kind, ExprKind::Path { segs, args: __pa } if segs.len() == 1 && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty())
                        && {
                            let ExprKind::Path { segs, .. } = &e.kind else {
                                unreachable!()
                            };
                            then_blk.stmts.iter().rev().any(|st| {
                                matches!(
                                    &st.kind,
                                    StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                        pat: Pat { kind: PatKind::Ident { name, subpat: None, .. }, .. },
                                        ty: None,
                                        init: Some(le),
                                        ..
                                    } if name == &segs[0] && expr_has_untyped_float(le)))
                            })
                        })
            })
        });
        let check_else_first = expected.is_none()
            && else_expr.is_some()
            && ((then_has_empty_ctor_tuple || then_has_untyped_local_tuple)
                && !is_untyped_int_expr(else_expr.unwrap())
                && !is_untyped_float_expr(else_expr.unwrap())
                && !is_bare_none_path(else_expr.unwrap())
                || then_all_need_hint
                    && !else_all_need_hint
                    && !is_untyped_int_expr(else_expr.unwrap())
                    && !is_untyped_float_expr(else_expr.unwrap())
                || (!expr_contains_let(cond)
                    && (then_is_bare_result
                        || then_blk.tail.as_deref().is_some_and(|t| {
                            expr_needs_inference_hint(t) || self.expr_has_unbound_generic_ret(t)
                        }))
                    && !(is_untyped_int_expr(else_expr.unwrap())
                        || is_untyped_float_expr(else_expr.unwrap())
                        || (!then_has_bare_none
                            && super::super::ast_util::expr_has_untyped_num_lit({
                                let ee = else_expr.unwrap();
                                match &ee.kind {
                                    ExprKind::Block { block, .. } => {
                                        block.tail.as_deref().unwrap_or(ee)
                                    }
                                    _ => ee,
                                }
                            }))
                        || is_bare_none_path(else_expr.unwrap())
                        || expr_first_branch_has_bare_none(else_expr.unwrap())
                        || (expr_needs_inference_hint(else_expr.unwrap())
                            && !matches!(&else_expr.unwrap().kind, ExprKind::Path { .. })
                            && !then_has_bare_none
                            && !then_is_bare_result
                            && self.quick_infer_expr_ty(else_expr.unwrap()).is_none())
                        || (!then_is_bare_result
                            && !then_has_bare_none
                            && (self.expr_has_unbound_generic_ret(else_expr.unwrap())
                                || {
                                    let ee = else_expr.unwrap();
                                    let e_tail = match &ee.kind {
                                        ExprKind::Block { block, .. } => {
                                            block.tail.as_deref().unwrap_or(ee)
                                        }
                                        _ => ee,
                                    };
                                    matches!(
                                    &e_tail.kind,
                                    ExprKind::StructLit(__sl)
                                        if { let StructLitExpr { path, ty_args, .. } = __sl.as_ref(); ty_args.is_empty()
                                            && (self
                                                .sema
                                                .resolve_generic_enum_variant_path(
                                                    path,
                                                    self.mod_id,
                                                )
                                                .is_some()
                                                || self
                                                    .sema
                                                    .resolve_generic_type_path(path, self.mod_id)
                                                    .is_some()) })
                                })))));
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
                            if let Some(unified) = self.unify_ref_deref_branch(ht.ty, he.ty) {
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
            let mut ht = ht;
            if caller_expected.is_none()
                && ht.ty != he.ty
                && ht.ty != TY_NEVER
                && he.ty != TY_NEVER
                && let TypeKind::Ref {
                    mutable: m1,
                    inner: i1,
                } = *self.sema.types.get(ht.ty)
                && matches!(self.sema.types.get(i1), TypeKind::Slice(e) if *e == TY_UNIT)
                && let TypeKind::Ref {
                    mutable: m2,
                    inner: i2,
                } = *self.sema.types.get(he.ty)
                && let Some(elem2) =
                    self.sema
                        .vec_elem_ty(i2)
                        .or_else(|| match *self.sema.types.get(i2) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                            _ => None,
                        })
                && elem2 != TY_UNIT
                && then_blk.stmts.is_empty()
                && then_blk.tail.as_deref().is_some_and(|t| {
                    let mut cur = t;
                    while let ExprKind::Block { block, .. } = &cur.kind {
                        if block.stmts.is_empty()
                            && let Some(bt) = block.tail.as_deref()
                        {
                            cur = bt;
                        } else {
                            break;
                        }
                    }
                    matches!(
                        &cur.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } if matches!(&inner.kind, ExprKind::Array(es) if es.is_empty())
                            || matches!(
                                &inner.kind,
                                ExprKind::Index { base, index }
                                    if matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
                                        && matches!(index.kind, ExprKind::Range { .. })
                            )
                    )
                })
            {
                let sl = self.sema.types.intern_slice(elem2);
                let sl_ref = self.sema.types.intern_ref(m1 && m2, sl);
                self.push_scope();
                if let Ok(rechecked) = self.check_block(then_blk, Some(sl_ref)) {
                    ht = rechecked;
                    ty = sl_ref;
                }
                self.pop_scope();
            }
            let ht = self.coerce_block(ht, ty)?;
            let he = self.coerce_expr(he, ty)?;
            return Ok(HirExpr {
                kind: HirExprKind::If {
                    cond: Box::new(hc),
                    then_blk: Box::new(ht),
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
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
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
                if let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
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
                && let Ok(vt) =
                    self.sema
                        .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], span)
            {
                expected = Some(vt);
            }
        }
        if expected.is_none()
            && then_blk.tail.as_deref().is_some_and(|t| {
                let mut cur = t;
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if block.stmts.is_empty()
                        && let Some(bt) = block.tail.as_deref()
                    {
                        cur = bt;
                    } else {
                        break;
                    }
                }
                matches!(
                    &cur.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } if matches!(&inner.kind, ExprKind::Array(es) if es.is_empty())
                        || matches!(
                            &inner.kind,
                            ExprKind::Index { base, index }
                                if matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
                                    && matches!(index.kind, ExprKind::Range { .. })
                        )
                )
            })
            && let Some(ee_ty) = else_expr.and_then(|ee| self.quick_infer_expr_ty(ee))
            && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(ee_ty)
            && let Some(elem) =
                self.sema
                    .vec_elem_ty(inner)
                    .or_else(|| match *self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                        _ => None,
                    })
        {
            let sl = self.sema.types.intern_slice(elem);
            expected = Some(self.sema.types.intern_ref(mutable, sl));
        }
        if expected.is_none()
            && then_blk.tail.as_deref().is_some_and(|t| {
                expr_needs_inference_hint(t)
                    || expr_is_closure_like(t)
                    || matches!(&t.kind, ExprKind::Async(_))
                    || matches!(
                        &t.kind,
                        ExprKind::Call { args, .. }
                            if args.len() == 1
                                && matches!(&args[0].kind, ExprKind::Async(_))
                    )
            })
            && let Some(ee_ty) = else_expr
                .filter(|ee| !super::super::ast_util::expr_has_untyped_num_lit(ee))
                .and_then(|ee| self.quick_infer_expr_ty(ee))
        {
            expected = Some(ee_ty);
        }
        let uninit_before = self.uninit_locals.clone();
        let is_vec_new_else = else_expr.is_some_and(|ee| {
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
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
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
                if let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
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
                    .and_then(|tid| self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item"))
                    .filter(|&it| !self.sema.types.is_unsized(it))
                    .and_then(|it| {
                        self.sema
                            .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(it)], span)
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
            let ee_same_generic_as_then = if ht.ty != TY_NEVER
                && let Some(&(then_gid, _)) = self.sema.mono_type_origin.get(&ht.ty)
            {
                let e_tail = match &ee.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(ee),
                    _ => ee,
                };
                match &e_tail.kind {
                    ExprKind::StructLit(__sl)
                        if let StructLitExpr { path, ty_args, .. } = __sl.as_ref()
                            && ty_args.is_empty() =>
                    {
                        self.sema
                            .resolve_generic_enum_variant_path(path, self.mod_id)
                            .map(|(g, _)| g)
                            .or_else(|| self.sema.resolve_generic_type_path(path, self.mod_id))
                            .is_some_and(|g| {
                                self.unwrap_generic_type_alias(g)
                                    == self.unwrap_generic_type_alias(then_gid)
                            })
                    }
                    _ => false,
                }
            } else {
                false
            };
            let prefer_expected = caller_expected.is_some_and(|exp| {
                !(ee_same_generic_as_then
                    && matches!(self.sema.types.get(exp), TypeKind::DynTrait(_)))
                    && (self.is_coercive_branch_expected(exp)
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
                        ))
            });
            let exp_else = if prefer_expected {
                caller_expected
            } else if ht.ty != TY_NEVER {
                Some(ht.ty)
            } else {
                expected
            };
            let wl_snap_else = self.sema.mono_worklist.len();
            let he = match self.check_expr(ee, exp_else) {
                Ok(v) => v,
                Err(err)
                    if caller_expected.is_none()
                        && exp_else == Some(ht.ty)
                        && err.message.starts_with("mismatched types")
                        && matches!(self.sema.types.get(ht.ty), TypeKind::Ref { .. }) =>
                {
                    self.sema.discard_mono_worklist_from(wl_snap_else);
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
            let mut ty =
                if prefer_expected && ht.ty != he.ty && ht.ty != TY_NEVER && he.ty != TY_NEVER {
                    caller_expected.unwrap()
                } else {
                    unify_branch_types(ht.ty, he.ty)
                };
            if caller_expected.is_none() && ht.ty != he.ty && ht.ty != TY_NEVER && he.ty != TY_NEVER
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
                            if let Some(unified) = self.unify_ref_deref_branch(ht.ty, he.ty) {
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
            let mut ht = ht;
            if caller_expected.is_none()
                && ht.ty != he.ty
                && ht.ty != TY_NEVER
                && he.ty != TY_NEVER
                && let TypeKind::Ref {
                    mutable: m1,
                    inner: i1,
                } = *self.sema.types.get(ht.ty)
                && matches!(self.sema.types.get(i1), TypeKind::Slice(e) if *e == TY_UNIT)
                && let TypeKind::Ref {
                    mutable: m2,
                    inner: i2,
                } = *self.sema.types.get(he.ty)
                && let Some(elem2) =
                    self.sema
                        .vec_elem_ty(i2)
                        .or_else(|| match *self.sema.types.get(i2) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                            _ => None,
                        })
                && elem2 != TY_UNIT
                && then_blk.stmts.is_empty()
                && then_blk.tail.as_deref().is_some_and(|t| {
                    let mut cur = t;
                    while let ExprKind::Block { block, .. } = &cur.kind {
                        if block.stmts.is_empty()
                            && let Some(bt) = block.tail.as_deref()
                        {
                            cur = bt;
                        } else {
                            break;
                        }
                    }
                    matches!(
                        &cur.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } if matches!(&inner.kind, ExprKind::Array(es) if es.is_empty())
                            || matches!(
                                &inner.kind,
                                ExprKind::Index { base, index }
                                    if matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
                                        && matches!(index.kind, ExprKind::Range { .. })
                            )
                    )
                })
            {
                let sl = self.sema.types.intern_slice(elem2);
                let sl_ref = self.sema.types.intern_ref(m1 && m2, sl);
                self.push_scope();
                if let Ok(rechecked) = self.check_block(then_blk, Some(sl_ref)) {
                    ht = rechecked;
                    ty = sl_ref;
                }
                self.pop_scope();
            }
            let ht = self.coerce_block(ht, ty)?;
            let he = self.coerce_expr(he, ty)?;
            Ok(HirExpr {
                kind: HirExprKind::If {
                    cond: Box::new(hc),
                    then_blk: Box::new(ht),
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
                    then_blk: Box::new(ht),
                    else_expr: None,
                },
                ty: TY_UNIT,
                span,
            })
        }
    }

    pub(super) fn check_if_let_expr(
        &mut self,
        pat: &Pat,
        scrutinee: &Expr,
        then_blk: &Block,
        else_expr: Option<&Expr>,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let scope_depth = self.scopes.len();
        let res = self.check_if_let_expr_inner(pat, scrutinee, then_blk, else_expr, expected, span);
        self.scopes.truncate(scope_depth);
        res
    }

    fn check_if_let_expr_inner(
        &mut self,
        pat: &Pat,
        scrutinee: &Expr,
        then_blk: &Block,
        else_expr: Option<&Expr>,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, then_blk, expected);
        let hs = self.check_expr(scrutinee, scrut_exp)?;
        let mut hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
        if matches!(pat.kind, PatKind::Slice(_))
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
            else_expr.and_then(|ee| self.quick_infer_expr_ty(ee))
        } else {
            None
        };
        let else_shadowed = else_expr.is_some_and(|ee| {
            let mut pnames = alloc::collections::BTreeSet::new();
            super::super::super::closures::collect_pat_bindings(pat, &mut pnames);
            pnames
                .iter()
                .any(|n| super::super::ast_util::expr_mentions_ident(ee, n))
        });
        self.push_scope();
        let hpat = self.check_pat(pat, sty)?;
        if expected.is_none()
            && !else_shadowed
            && let Some(ee) = else_expr
            && let Some(inferred_if_ty) = self.infer_if_branches_expected(then_blk, ee, span)
        {
            expected = Some(inferred_if_ty);
        }
        if expected.is_none()
            && let Some(ee) = else_expr
            && let Some((ht, he, res_ty)) = self.try_check_either_branches(then_blk, ee, span)?
        {
            let then_expr = HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(ht),
                },
                ty: res_ty,
                span: then_blk.span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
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
                            body: he,
                            span,
                        },
                    ],
                    drop_before_else: true,
                })),
                ty: res_ty,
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
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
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
                if let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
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
                && let Ok(vt) =
                    self.sema
                        .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], span)
            {
                expected = Some(vt);
            }
        }
        if expected.is_none()
            && then_blk.tail.as_deref().is_some_and(|t| {
                let mut cur = t;
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if block.stmts.is_empty()
                        && let Some(bt) = block.tail.as_deref()
                    {
                        cur = bt;
                    } else {
                        break;
                    }
                }
                matches!(
                    &cur.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } if matches!(&inner.kind, ExprKind::Array(es) if es.is_empty())
                        || matches!(
                            &inner.kind,
                            ExprKind::Index { base, index }
                                if matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
                                    && matches!(index.kind, ExprKind::Range { .. })
                        )
                )
            })
            && let Some(ee_ty) = else_expr.and_then(|ee| self.quick_infer_expr_ty(ee))
            && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(ee_ty)
            && let Some(elem) =
                self.sema
                    .vec_elem_ty(inner)
                    .or_else(|| match *self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(e),
                        _ => None,
                    })
        {
            let sl = self.sema.types.intern_slice(elem);
            expected = Some(self.sema.types.intern_ref(mutable, sl));
        }
        if expected.is_none()
            && then_blk.tail.as_deref().is_some_and(|t| {
                expr_needs_inference_hint(t)
                    || expr_is_closure_like(t)
                    || matches!(&t.kind, ExprKind::Async(_))
                    || matches!(
                        &t.kind,
                        ExprKind::Call { args, .. }
                            if args.len() == 1
                                && matches!(&args[0].kind, ExprKind::Async(_))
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
                        if let ExprKind::Path { segs, args: __pa } = &t.kind
                            && segs.len() == 1
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                        {
                            for st in block.stmts.iter().rev() {
                                if let StmtKind::Let(__ls) = &st.kind
                                    && let LetStmt {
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
                                    } = __ls.as_ref()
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
                    } => {
                        then_blk.tail.as_deref().is_some_and(go)
                            && else_expr.as_deref().is_none_or(go)
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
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
            let ht_res = self.check_block_inner(then_blk, (he.ty != TY_NEVER).then_some(he.ty));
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
            let is_vec_new_else = else_expr.is_some_and(|ee| {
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
                                ExprKind::Path { segs, args: __pa }
                                    if __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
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
                    if let ExprKind::MethodCall(__mc) = &inner.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            ty_args,
                            args,
                        } = __mc.as_ref()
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
                    .and_then(|tid| self.sema.resolve_assoc_type(hrecv.ty, Some(tid), "Item"))
                    .filter(|&it| !self.sema.types.is_unsized(it))
                    .and_then(|it| {
                        self.sema
                            .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(it)], span)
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
                    && let Some(ee) = else_expr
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
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && segs.len() >= 2
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && matches!(segs.last().map(String::as_str), Some("default" | "new"))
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
                    let prev_ep = self.expected_partial_ty.replace((self.mod_id, pte, None));
                    let r = self.check_block_inner(then_blk, None);
                    self.expected_partial_ty = prev_ep;
                    r?
                } else {
                    self.check_block_inner(then_blk, expected)?
                }
            };
            self.pop_scope();
            let (else_body, ty) = if let Some(ee) = else_expr {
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
                let wl_snap_else = self.sema.mono_worklist.len();
                let he = match self.check_expr(ee, exp_else) {
                    Ok(v) => v,
                    Err(err)
                        if caller_expected.is_none()
                            && exp_else == Some(ht.ty)
                            && err.message.starts_with("mismatched types")
                            && matches!(self.sema.types.get(ht.ty), TypeKind::Ref { .. }) =>
                    {
                        self.sema.discard_mono_worklist_from(wl_snap_else);
                        match self.check_expr(ee, None) {
                            Ok(v) => v,
                            Err(_) => {
                                self.sema.discard_mono_worklist_from(wl_snap_else);
                                return Err(err);
                            }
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
                block: Box::new(ht_coerced),
            },
            ty: if else_expr.is_some() { ty } else { TY_UNIT },
            span: then_blk.span,
        };
        Ok(HirExpr {
            kind: HirExprKind::Match(Box::new(HirMatch {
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
            })),
            ty,
            span,
        })
    }

    fn try_check_either_branches(
        &mut self,
        then_blk: &Block,
        ee: &Expr,
        span: Span,
    ) -> Result<Option<(HirBlock, HirExpr, TypeId)>, RustError> {
        let Some(then_tail) = then_blk.tail.as_deref() else {
            return Ok(None);
        };
        let Some((else_stmts, else_tail)) = (match &ee.kind {
            ExprKind::Block { block, .. } => {
                block.tail.as_deref().map(|t| (block.stmts.as_slice(), t))
            }
            _ => Some((&[][..], ee)),
        }) else {
            return Ok(None);
        };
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
            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                return None;
            };
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if !parent_ty_args.is_empty() || !ty_args.is_empty() {
                return None;
            }
            let (gid, vidx) = sema.resolve_generic_enum_variant_path(segs, mod_id)?;
            let tpl = &sema.generic_types[gid.0 as usize];
            if vidx < 2
                && (tpl.generics.len() == 2 || (tpl.generics.len() == 1 && tpl.name == "Cow"))
            {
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
        ) -> Option<(GenericTypeId, usize, &'b Expr, usize)> {
            if let Some((g, v, arg)) = extract_enum2_call(sema, mod_id, e) {
                return Some((g, v, arg, stmts.len()));
            }
            if let ExprKind::Path { segs, args: __pa } = &e.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && let Some(Stmt {
                    kind: StmtKind::Let(__ls),
                    ..
                }) = stmts.last()
                && let LetStmt {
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
                } = __ls.as_ref()
                && name == &segs[0]
                && let Some((g, v, arg)) = extract_enum2_call(sema, mod_id, ie)
            {
                return Some((g, v, arg, stmts.len() - 1));
            }
            None
        }
        let Some((lgid, lv, rv, then_pre_len, else_pre_len, l_arg, r_arg, tup_slot)) =
            (if let (Some((lgid, lv, la0, t_pre)), Some((rgid, rv, ra0, e_pre))) = (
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
                    let (lgid, lv, la0, t_pre) =
                        resolve_tail_enum2(self.sema, self.mod_id, &then_blk.stmts, &t_es[slot])?;
                    let (rgid, rv, ra0, e_pre) =
                        resolve_tail_enum2(self.sema, self.mod_id, else_stmts, &e_es[slot])?;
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
            })
        else {
            return Ok(None);
        };
        type EitherBranchRes = Result<(Vec<HirStmt>, HirExpr, Vec<(usize, HirExpr)>), RustError>;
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
            let prev_rpit = self.expected_rpit_assoc.take();
            if let Some(item_ty) = self.rpit_iter_item {
                self.expected_rpit_assoc =
                    Some((String::from("Iterator"), String::from("Item"), item_ty));
            }
            let hl_res = self.check_expr(l_arg, None);
            self.expected_rpit_assoc = prev_rpit;
            let hl = hl_res?;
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
            let prev_rpit = self.expected_rpit_assoc.take();
            if let Some(item_ty) = self.rpit_iter_item {
                self.expected_rpit_assoc =
                    Some((String::from("Iterator"), String::from("Item"), item_ty));
            }
            let hr_res = self.check_expr(r_arg, None);
            self.expected_rpit_assoc = prev_rpit;
            let hr = hr_res?;
            let mut other_e = Vec::new();
            if let Some((slot, _, e_es)) = tup_slot {
                for (j, ee_j) in e_es.iter().enumerate() {
                    if j != slot {
                        let exp_j = other_t.iter().find(|(k, _)| *k == j).map(|(_, h)| h.ty);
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
        let is_cow = self.sema.generic_types[lgid.0 as usize].generics.len() == 1;
        let margs = if is_cow {
            let borrowed_ty = if lv == 0 { hl.ty } else { hr.ty };
            let b_ty = self
                .sema
                .types
                .deref_inner(borrowed_ty)
                .unwrap_or(borrowed_ty);
            vec![MonoArg::Type(b_ty)]
        } else if lv == 0 {
            vec![MonoArg::Type(hl.ty), MonoArg::Type(hr.ty)]
        } else {
            vec![MonoArg::Type(hr.ty), MonoArg::Type(hl.ty)]
        };
        let either_ty = self.sema.instantiate_generic_type_mono(lgid, margs, span)?;
        let (ldisc, rdisc, lf_ty, rf_ty) = match self.sema.types.get(either_ty) {
            TypeKind::Enum(et) => (
                et.variants.get(lv).map_or(lv as i128, |v| v.discriminant),
                et.variants.get(rv).map_or(rv as i128, |v| v.discriminant),
                et.variants
                    .get(lv)
                    .and_then(|v| v.fields.first())
                    .map(|f| f.ty),
                et.variants
                    .get(rv)
                    .and_then(|v| v.fields.first())
                    .map(|f| f.ty),
            ),
            _ => (lv as i128, rv as i128, None, None),
        };
        let hl = if let Some(lt) = lf_ty
            && hl.ty != lt
        {
            self.coerce_expr(hl, lt)?
        } else {
            hl
        };
        let hr = if let Some(rt) = rf_ty
            && hr.ty != rt
        {
            self.coerce_expr(hr, rt)?
        } else {
            hr
        };
        let then_enum = HirExpr {
            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: lv,
                discriminant: ldisc,
                fields: vec![(0, hl)],
            })),
            ty: either_ty,
            span: then_tail.span,
        };
        let else_enum = HirExpr {
            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: rv,
                discriminant: rdisc,
                fields: vec![(0, hr)],
            })),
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
                    block: Box::new(HirBlock {
                        stmts: e_hstmts,
                        tail: Some(Box::new(else_init)),
                        ty: res_ty,
                        span: ee.span,
                    }),
                },
                ty: res_ty,
                span: ee.span,
            }
        };
        Ok(Some((ht, he, res_ty)))
    }

    pub(super) fn check_loop_expr(
        &mut self,
        label: Option<String>,
        body: &Block,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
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
                        StmtKind::Let(__ls) => {
                            let LetStmt {
                                pat,
                                ty,
                                init,
                                else_blk,
                                ..
                            } = __ls.as_ref();
                            if let Some(e) = init {
                                collect_expr_breaks(this, e, target_label, inside_inner_loop, out);
                            }
                            if let Some(eb) = else_blk {
                                collect_loop_breaks(this, eb, target_label, inside_inner_loop, out);
                            }
                            let bty = ty
                                .as_ref()
                                .and_then(|te| {
                                    this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|e| this.quick_infer_expr_ty(e))
                                });
                            if let Some(bt) = bty {
                                this.push_pat_hint_bindings(pat, bt, "");
                            }
                        }
                        StmtKind::Expr { expr, .. } => {
                            collect_expr_breaks(this, expr, target_label, inside_inner_loop, out);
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
                                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                            {
                                match segs.last().map(String::as_str) {
                                    Some("Ok") => {
                                        this.quick_infer_expr_ty(&args[0]).map(|t| (true, t))
                                    }
                                    Some("Err") => {
                                        this.quick_infer_expr_ty(&args[0]).map(|t| (false, t))
                                    }
                                    _ => None,
                                }
                            } else {
                                None
                            };
                            out.push((v, inf, ok_err));
                        }
                    }
                    ExprKind::Block { block, .. } => {
                        collect_loop_breaks(this, block, target_label, inside_inner_loop, out);
                    }
                    ExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        collect_expr_breaks(this, cond, target_label, inside_inner_loop, out);
                        collect_loop_breaks(this, then_blk, target_label, inside_inner_loop, out);
                        if let Some(ee) = else_expr {
                            collect_expr_breaks(this, ee, target_label, inside_inner_loop, out);
                        }
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } = __il.as_ref();
                        collect_expr_breaks(this, scrutinee, target_label, inside_inner_loop, out);
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, "");
                        }
                        collect_loop_breaks(this, then_blk, target_label, inside_inner_loop, out);
                        this.hint_env.truncate(mark);
                        if let Some(ee) = else_expr {
                            collect_expr_breaks(this, ee, target_label, inside_inner_loop, out);
                        }
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        collect_expr_breaks(this, scrutinee, target_label, inside_inner_loop, out);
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
                                        PatKind::TupleStruct(__ts)
                                            if let TupleStructPat { path, elems, .. } =
                                                __ts.as_ref()
                                                && path.len() >= 2 =>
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
                                                for (ep, f) in elems.iter().zip(v.fields.iter()) {
                                                    this.push_pat_hint_bindings(ep, f.ty, "");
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
                    ExprKind::Loop { body: lb, .. } if target_label.is_some() => {
                        collect_loop_breaks(this, lb, target_label, true, out);
                    }
                    ExprKind::While(__wh)
                        if let WhileExpr { body: lb, .. } = __wh.as_ref()
                            && target_label.is_some() =>
                    {
                        collect_loop_breaks(this, lb, target_label, true, out);
                    }
                    ExprKind::WhileLet(__wl)
                        if let WhileLetExpr { body: lb, .. } = __wl.as_ref()
                            && target_label.is_some() =>
                    {
                        collect_loop_breaks(this, lb, target_label, true, out);
                    }
                    ExprKind::For(__fe)
                        if let ForExpr { body: lb, .. } = __fe.as_ref()
                            && target_label.is_some() =>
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
            label,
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
                body: Box::new(hb),
            },
            ty,
            span,
        })
    }

    pub(super) fn check_while_expr(
        &mut self,
        label: Option<String>,
        cond: &Expr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let lid = self.sema.fresh_label_id();
        self.loops.push(LoopCtx {
            label,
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
                    then_blk: Box::new(HirBlock {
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
                    }),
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
                body: Box::new(HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span: body.span,
                }),
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn check_while_let_expr(
        &mut self,
        label: Option<String>,
        pat: &Pat,
        scrutinee: &Expr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let lid = self.sema.fresh_label_id();
        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        let scrut_exp = self.infer_let_scrutinee_hint(pat, scrutinee, body, None);
        let hs = self.check_expr(scrutinee, scrut_exp)?;
        let mut hs = self.maybe_deref_slice_scrutinee(scrutinee, hs);
        if matches!(pat.kind, PatKind::Slice(_))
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
                kind: HirExprKind::Match(Box::new(HirMatch {
                    scrutinee: Box::new(hs),
                    arms: vec![
                        HirMatchArm {
                            pat: hpat,
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(hb),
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
                })),
                ty: TY_UNIT,
                span,
            },
            span,
        };
        Ok(HirExpr {
            kind: HirExprKind::Loop {
                label_id: lid,
                body: Box::new(HirBlock {
                    stmts: vec![match_stmt],
                    tail: None,
                    ty: TY_UNIT,
                    span: body.span,
                }),
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn check_return_expr(
        &mut self,
        value: Option<&Expr>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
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
                        && let ExprKind::Async(__ae) = &v.kind
                        && let AsyncExpr {
                            is_move,
                            ret,
                            body,
                            capture_all_locals,
                        } = __ae.as_ref()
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
                        && let ExprKind::Path { segs, args: __pa } = &v.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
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
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && matches!(segs.last().map(String::as_str), Some("Ok" | "Ready"))
                    {
                        if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                            let gf = self.sema.generic_fns[gfid.0 as usize].clone();
                            if let Some(ref ret_te) = gf.decl.ret {
                                let (umod, exp_te) =
                                    self.expand_type_alias_for_unify(gf.mod_id, ret_te.clone());
                                if let TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                } = &exp_te.kind
                                    && rsegs.last().map(String::as_str) == Some("Result")
                                    && let Some(GenericArg::Type(err_te)) = rargs.get(1)
                                    && !type_expr_has_infer(err_te)
                                    && let Ok(err_ty) = self.sema.resolve_type(err_te, umod, None)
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
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr {
                                        method: am,
                                        args: aargs,
                                        ..
                                    } = __mc.as_ref();
                                    am == "into_vec" && aargs.is_empty()
                                }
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
                                        })]
                                        .into(),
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
                                        ]
                                        .into(),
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
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("Ok")
                        && let Ok(hok) = self.check_expr(&args[0], None)
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![
                                MonoArg::Type(hok.ty),
                                MonoArg::Type(self.provisional_result_err.unwrap_or(TY_UNIT)),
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
                        && (self.provisional_result_ok.is_none()
                            || self.provisional_result_err.is_none())
                        && let ExprKind::Call { callee, args } = &v.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("Err")
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let (ok_from_pr, err_from_pr) = {
                            if let Some((pr_mod, pr_te, pr_subst)) = self.partial_rpit_ret.clone() {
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
                                                    TypeExprKind::ImplTrait(_)
                                                        | TypeExprKind::ImplFn(_)
                                                ) =>
                                        {
                                            self.sema.resolve_type(ok_te, umod, self.self_ty).ok()
                                        }
                                        _ => None,
                                    };
                                    let err_r = match pr_args.get(1) {
                                        Some(GenericArg::Type(err_te))
                                            if !type_expr_has_infer(err_te)
                                                && !matches!(
                                                    err_te.kind,
                                                    TypeExprKind::ImplTrait(_)
                                                        | TypeExprKind::ImplFn(_)
                                                ) =>
                                        {
                                            self.sema.resolve_type(err_te, umod, self.self_ty).ok()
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
                        let ok_t = self.provisional_result_ok.or(ok_from_pr);
                        if let Ok(pt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![
                                MonoArg::Type(ok_t.unwrap_or(TY_UNIT)),
                                MonoArg::Type(herr.ty),
                            ],
                            v.span,
                        ) {
                            self.provisional_result_err.get_or_insert(herr.ty);
                            if ok_t.is_some() {
                                self.inferred_ret = Some(pt);
                                if self.provisional_result_ok.is_some() {
                                    self.provisional_try_ret = Some(pt);
                                    self.rpit_needs_recheck = true;
                                }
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
                        && (self.provisional_result_ok.is_none()
                            || self.provisional_result_err.is_none())
                        && let ExprKind::Call { callee, args } = &v.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some("Err")
                        && self.expr_has_unbound_generic_ret(&args[0])
                    {
                        self.rpit_needs_recheck = true;
                        None
                    } else if self.inferred_ret.is_none()
                        && self.provisional_result_ok.is_none()
                        && {
                            let mut base = v;
                            let mut peeled_err_method = false;
                            while let ExprKind::MethodCall(__mc) = &base.kind
                                && let MethodCallExpr {
                                    receiver, method, ..
                                } = __mc.as_ref()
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
                                                ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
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
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some((egid, vidx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                        && vidx < 2
                        && self.sema.generic_types[egid.0 as usize].generics.len() == 2
                        && Some(egid) != self.sema.core_result_gid()
                        && self
                            .provisional_either_arm
                            .is_none_or(|(pe, pv, _)| pe == egid && pv == vidx)
                        && let Ok(harg) = {
                            let prev_afo = self.arg_future_output;
                            if self.arg_future_output.is_none() && self.rpit_future_output.is_some()
                            {
                                self.arg_future_output = self.rpit_future_output;
                            }
                            let r = self.check_expr(
                                &args[0],
                                self.provisional_either_arm.and_then(|(pe, pv, pt)| {
                                    (pe == egid && pv == vidx).then_some(pt)
                                }),
                            );
                            self.arg_future_output = prev_afo;
                            r
                        }
                    {
                        self.provisional_either_arm
                            .get_or_insert((egid, vidx, harg.ty));
                        Some(Box::new(HirExpr {
                            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                variant_idx: vidx,
                                discriminant: vidx as i128,
                                fields: vec![(0, harg)],
                            })),
                            ty: TY_UNIT,
                            span: v.span,
                        }))
                    } else if self.inferred_ret.is_none()
                        && let ExprKind::MethodCall(__mc) = &v.kind
                        && let MethodCallExpr {
                            receiver: into_recv,
                            method: into_m,
                            ty_args: into_ta,
                            args: into_args,
                        } = __mc.as_ref()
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
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.last().map(String::as_str) == Some("Ready")
                        )
                        && let ExprKind::Call { callee, args } = &r_args[0].kind
                        && args.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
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
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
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
                                let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                                    return None;
                                };
                                let parent_ty_args = __pa.parent_ty_args();
                                let ty_args = __pa.ty_args();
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
                                let gens = &self.sema.generic_types[ugid.0 as usize].generics;
                                let first_is_ty =
                                    matches!(gens.first(), Some(GenericParam::Type(_)));
                                let rest_defaulted = gens.get(1..).is_some_and(|rest| {
                                    rest.iter().all(|gp| match gp {
                                        GenericParam::Type(t) => t.default.is_some(),
                                        GenericParam::Const(c) => c.default.is_some(),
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
                                    && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                        rgid,
                                        vec![MonoArg::Type(TY_UNIT), MonoArg::Type(nom_e)],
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
                                    && (self.rpit_needs_recheck || self.is_inferring_ret) =>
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
}
