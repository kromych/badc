//! `try` block and `?` operator desugaring and type checking.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(crate) fn check_try_block(
        &mut self,
        ty_ann: Option<&TypeExpr>,
        body: &Block,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let ann_ty = match ty_ann {
            Some(te) if !super::super::ast_util::type_expr_has_infer(te) => {
                Some(self.sema.resolve_type(te, self.mod_id, self.self_ty)?)
            }
            _ => None,
        };
        let eff_expected = ann_ty.or(expected);
        let lbl = self.sema.fresh_label_id();
        let saved_try_lbl = self.try_block_label.replace(lbl);
        let saved_outer = self.outer_fn_ret_ty;
        if self.outer_fn_ret_ty.is_none() {
            self.outer_fn_ret_ty = Some((self.is_inferring_ret, self.ret_ty));
        }
        let saved_ret_ty = self.ret_ty;
        let saved_is_inf = self.is_inferring_ret;
        let saved_inferred_ret = self.inferred_ret;
        let saved_prov_try = self.provisional_try_ret;

        let extract_ok_inner = |sema: &crate::rust::sema::Sema, ty: TypeId| -> Option<TypeId> {
            if let TypeKind::Enum(et) = sema.types.get(ty) {
                et.variants
                    .iter()
                    .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
            } else {
                None
            }
        };

        let run_res = (|| -> Result<(HirBlock, TypeId), RustError> {
            if let Some(exp_ty) = eff_expected {
                self.ret_ty = exp_ty;
                self.is_inferring_ret = false;
                self.inferred_ret = None;
                self.provisional_try_ret = None;
                let ok_exp = extract_ok_inner(self.sema, exp_ty);
                let hblk = self.check_block(body, ok_exp)?;
                Ok((hblk, exp_ty))
            } else {
                self.ret_ty = TY_UNIT;
                self.is_inferring_ret = true;
                self.inferred_ret = None;
                self.provisional_try_ret = None;
                let locals_snap = self.locals.len();
                let wl_snap = self.sema.mono_worklist.len();
                let uninit_snap = self.uninit_locals.clone();
                let hblk = self.check_block(body, None)?;
                let prov = self.provisional_try_ret.or(self.inferred_ret);
                let body_ty = if hblk.ty == TY_NEVER {
                    prov.and_then(|pt| extract_ok_inner(self.sema, pt))
                        .unwrap_or(TY_UNIT)
                } else {
                    hblk.ty
                };
                let final_ty = if let Some(pt) = prov
                    && let TypeKind::Enum(et) = self.sema.types.get(pt).clone()
                {
                    if let Some(err_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && let Some(rgid) = self.sema.core_result_gid()
                    {
                        self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(body_ty), MonoArg::Type(err_v.fields[0].ty)],
                            span,
                        )?
                    } else if et.variants.iter().any(|v| v.name == "None")
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(body_ty)],
                            span,
                        )?
                    } else {
                        pt
                    }
                } else if let Some(ogid) = self.sema.core_option_gid() {
                    self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(body_ty)],
                        span,
                    )?
                } else {
                    body_ty
                };
                if prov.is_some_and(|pt| pt != final_ty) {
                    self.locals.truncate(locals_snap);
                    self.sema.discard_mono_worklist_from(wl_snap);
                    self.uninit_locals = uninit_snap;
                    self.ret_ty = final_ty;
                    self.is_inferring_ret = false;
                    self.inferred_ret = None;
                    self.provisional_try_ret = None;
                    let ok_exp = extract_ok_inner(self.sema, final_ty);
                    let hblk2 = self.check_block(body, ok_exp)?;
                    self.sema
                        .resurrect_discarded_fns_in_block(&hblk2.stmts, hblk2.tail.as_deref());
                    Ok((hblk2, final_ty))
                } else {
                    Ok((hblk, final_ty))
                }
            }
        })();

        self.try_block_label = saved_try_lbl;
        self.outer_fn_ret_ty = saved_outer;
        self.ret_ty = saved_ret_ty;
        self.is_inferring_ret = saved_is_inf;
        self.inferred_ret = saved_inferred_ret;
        self.provisional_try_ret = saved_prov_try;

        let (mut hblk, out_ty) = run_res?;
        if hblk.ty != TY_NEVER
            && let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone()
            && let Some((ok_idx, ok_v)) = et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
        {
            let tail_expr = hblk.tail.take().map(|b| *b).unwrap_or(HirExpr {
                kind: HirExprKind::Unit,
                ty: TY_UNIT,
                span,
            });
            let coerced = self.coerce_expr(tail_expr, ok_v.fields[0].ty)?;
            hblk.tail = Some(Box::new(HirExpr {
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: ok_idx,
                    discriminant: ok_v.discriminant,
                    fields: vec![(0, coerced)],
                })),
                ty: out_ty,
                span,
            }));
        }
        hblk.ty = out_ty;
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: Some(lbl),
                block: Box::new(hblk),
            },
            ty: out_ty,
            span,
        })
    }

    pub(crate) fn check_try_expr(
        &mut self,
        inner: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let skip_err_hint = matches!(
            &inner.kind,
            ExprKind::MethodCall(__mc)
                if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); matches!(
                    method.as_str(),
                    "map_err"
                        | "or"
                        | "or_else"
                        | "ok_or"
                        | "ok_or_else"
                        | "context"
                        | "with_context"
                        | "or_raise"
                        | "or_error"
                        | "optional"
                        | "ok"
                )
                || (matches!(method.as_str(), "collect" | "try_collect")
                    && !ty_args.is_empty()
                    && ty_args.iter().any(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(te) if super::super::ast_util::type_expr_has_infer(te)
                        )
                    }))
                || (method == "transpose"
                    && matches!(
                        &inner.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { receiver, .. } = __mc.as_ref(); matches!(
                                &receiver.kind,
                                ExprKind::MethodCall(__mc1)
                                    if { let MethodCallExpr { method: rm, .. } = __mc1.as_ref(); matches!(rm.as_str(), "map" | "then" | "and_then") }) })) })
            || {
                let mut cur = inner;
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if let Some(t) = block.tail.as_deref() {
                        cur = t;
                    } else {
                        break;
                    }
                }
                matches!(
                    &cur.kind,
                    ExprKind::Field {
                        base,
                        field: FieldName::Named(fnm),
                    } if fnm == "await"
                        && matches!(
                            &base.kind,
                            ExprKind::Call { callee, .. }
                                if matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("poll_fn")
                                )
                        )
                )
            }
            || matches!(&inner.kind, ExprKind::Loop { body, .. } if {
                fn expr_has_err_break(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Break { value: Some(v), .. } => matches!(
                            &v.kind,
                            ExprKind::Call { callee, args } if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, args: __pa }
                                        if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && segs.last().map(String::as_str) == Some("Err")
                                )
                        ),
                        ExprKind::Block { block, .. } => blk_has_err_break(block),
                        ExprKind::If { then_blk, else_expr, .. } => {
                            blk_has_err_break(then_blk)
                                || else_expr.as_deref().is_some_and(expr_has_err_break)
                        }
                        ExprKind::IfLet(il) => {
                            blk_has_err_break(&il.then_blk)
                                || il.else_expr.as_deref().is_some_and(expr_has_err_break)
                        }
                        ExprKind::Match { arms, .. } => {
                            arms.iter().any(|a| expr_has_err_break(&a.body))
                        }
                        _ => false,
                    }
                }
                fn blk_has_err_break(b: &Block) -> bool {
                    b.stmts.iter().any(|s| match &s.kind {
                        StmtKind::Expr { expr, .. } => expr_has_err_break(expr),
                        StmtKind::Let(__ls) => { let LetStmt { init, else_blk, .. } = __ls.as_ref();
                            init.as_ref().is_some_and(expr_has_err_break)
                                || else_blk.as_ref().is_some_and(blk_has_err_break)
                        }
                        StmtKind::Item(_) => false,
                    }) || b.tail.as_deref().is_some_and(expr_has_err_break)
                }
                blk_has_err_break(body)
            })
            || matches!(
                &inner.kind,
                ExprKind::Match { arms, .. }
                    if (arms.len() == 2
                        && matches!(
                            &arms[0].body.kind,
                            ExprKind::Path { segs, .. }
                                if segs.len() == 1 && segs[0] == "__ready_val"
                        ))
                        || arms.iter().any(|a| {
                            matches!(
                                &a.body.kind,
                                ExprKind::Call { callee, args }
                                    if args.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, args: __pa }
                                                if __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                                    && segs.last().map(String::as_str) == Some("Err")
                                        )
                                        && matches!(
                                            &args[0].kind,
                                            ExprKind::Path { segs, args: __pa }
                                                if segs.len() == 1
                                                    && __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                        )
                            )
                        })
            );
        let prev_try_ok = self.try_ok_hint;
        let prev_try_err = self.try_err_hint;
        let saved_try_csig = self.expected_closure_sig.clone();
        let mut set_try_csig = false;
        let inner_exp = if skip_err_hint {
            self.try_ok_hint = expected;
            // For `.map_err(Spanned::from)?` / `.map_err(From::from)?` / `.map_err(Into::into)?`,
            // pass the enclosing function's `Err` type as the expected closure return type so
            // generic `From::from` doesn't pick the identity `From<T> for T` impl.
            if let ExprKind::MethodCall(__mc) = &inner.kind
                && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                && matches!(method.as_str(), "map_err" | "ok_or_else" | "ok_or")
                && args.len() == 1
                && let Some(enclosing_err_ty) = {
                    let extract_err = |ty: TypeId| -> Option<TypeId> {
                        let TypeKind::Enum(et) = self.sema.types.get(ty) else {
                            return None;
                        };
                        et.variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty)
                    };
                    extract_err(self.ret_ty)
                        .or_else(|| {
                            let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty) else {
                                return None;
                            };
                            let ready_ty = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ready" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)?;
                            extract_err(ready_ty).or_else(|| {
                                let TypeKind::Enum(opt_et) = self.sema.types.get(ready_ty) else {
                                    return None;
                                };
                                let some_ty = opt_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)?;
                                extract_err(some_ty)
                            })
                        })
                        .or(self.provisional_result_err)
                }
            {
                if method != "ok_or"
                    || self
                        .quick_infer_expr_ty(&args[0])
                        .is_none_or(|at| at == enclosing_err_ty)
                {
                    self.try_err_hint = Some(enclosing_err_ty);
                }
                let needs_err_ret_hint = method != "ok_or"
                    && match &args[0].kind {
                        ExprKind::Path { segs, args: __pa } => {
                            let parent_ty_args = __pa.parent_ty_args();
                            let ty_args = __pa.ty_args();
                            parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && (matches!(
                                    segs.last().map(String::as_str),
                                    Some("from" | "into")
                                ) || (segs.len() >= 2
                                    && self
                                        .sema
                                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                                        .is_some()))
                        }
                        ExprKind::Closure { body, .. } => {
                            let mut tail = body.as_ref();
                            while let ExprKind::Block { block, .. } = &tail.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    tail = t;
                                } else {
                                    break;
                                }
                            }
                            match &tail.kind {
                                ExprKind::MethodCall(__mc) => {
                                    let MethodCallExpr {
                                        method: tm,
                                        ty_args: tta,
                                        args: ta,
                                        ..
                                    } = __mc.as_ref();
                                    (tm == "into" && tta.is_empty() && ta.is_empty())
                                        || self.expr_has_unbound_generic_ret(tail)
                                        || ta.iter().any(|a| {
                                            matches!(
                                                &a.kind,
                                                ExprKind::Closure { body: cb, .. }
                                                    if self.expr_has_unbound_generic_ret(cb)
                                            )
                                        })
                                }
                                ExprKind::Call { callee, args } => {
                                    let is_concrete_other_ret = matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty()
                                            && (self
                                                .sema
                                                .resolve_enum_variant_path(
                                                    segs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .is_some_and(|(et, _)| et != enclosing_err_ty)
                                                || self
                                                    .sema
                                                    .resolve_fn_path(
                                                        segs,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    .is_some_and(|fid| {
                                                        self.sema.fn_sigs[fid.0 as usize].ret
                                                            != enclosing_err_ty
                                                    }))
                                    );
                                    (!is_concrete_other_ret
                                        && args
                                            .iter()
                                            .any(|a| self.expr_has_unbound_generic_ret(a)))
                                        || matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && ((matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("from" | "into")
                                                ) && (segs.len() == 1
                                                    || matches!(
                                                        segs[segs.len() - 2].as_str(),
                                                        "From" | "Into"
                                                    )))
                                                    || (segs.len() >= 2
                                                        && self
                                                            .sema
                                                            .resolve_trait_path(
                                                                &segs[..segs.len() - 1],
                                                                self.mod_id,
                                                            )
                                                            .is_some())
                                                    || (self
                                                        .sema
                                                        .resolve_enum_variant_path(
                                                            segs,
                                                            self.mod_id,
                                                            self.self_ty,
                                                        )
                                                        .is_none()
                                                        && self
                                                            .sema
                                                            .resolve_generic_enum_variant_path(
                                                                segs,
                                                                self.mod_id,
                                                            )
                                                            .is_some_and(|(g, _)| {
                                                                let eg =
                                                                    self.unwrap_generic_type_alias(
                                                                        g,
                                                                    );
                                                                self.sema
                                                                    .mono_type_origin
                                                                    .get(&enclosing_err_ty)
                                                                    .is_some_and(|(tg, _)| {
                                                                        *tg == eg
                                                                    })
                                                            })))
                                        )
                                }
                                ExprKind::Tuple(es) => es.iter().any(|e| {
                                    super::super::ast_util::is_bare_none_path(e)
                                        || super::super::expr_needs_inference_hint(e)
                                }),
                                ExprKind::Path { segs, args: __pa } => {
                                    let parent_ty_args = __pa.parent_ty_args();
                                    let ty_args = __pa.ty_args();
                                    parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && self
                                            .sema
                                            .resolve_enum_variant_path(
                                                segs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .is_none()
                                        && self
                                            .sema
                                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                                            .is_some_and(|(g, _)| {
                                                let eg = self.unwrap_generic_type_alias(g);
                                                self.sema
                                                    .mono_type_origin
                                                    .get(&enclosing_err_ty)
                                                    .is_some_and(|(tg, _)| *tg == eg)
                                            })
                                }
                                _ => false,
                            }
                        }
                        _ => false,
                    };
                if needs_err_ret_hint {
                    self.expected_closure_sig = Some((Vec::new(), Some(enclosing_err_ty)));
                    set_try_csig = true;
                } else if method != "ok_or"
                    && let ExprKind::Closure { body, .. } = &args[0].kind
                {
                    let mut tail = body.as_ref();
                    while let ExprKind::Block { block, .. } = &tail.kind {
                        if let Some(t) = block.tail.as_deref() {
                            tail = t;
                        } else {
                            break;
                        }
                    }
                    if let Some(src_err_ty) =
                        self.infer_generic_enum_from_target(tail, enclosing_err_ty)
                    {
                        self.expected_closure_sig = Some((Vec::new(), Some(src_err_ty)));
                        set_try_csig = true;
                    }
                }
            }
            None
        } else {
            if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                && let Some(err_v) = ret_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                self.try_err_hint = Some(err_v.fields[0].ty);
            }
            let mut err_inner = inner;
            while let ExprKind::Block { block, .. } = &err_inner.kind
                && block.stmts.is_empty()
                && let Some(t) = block.tail.as_deref()
            {
                err_inner = t;
            }
            let eff_expected = expected.or_else(|| {
                matches!(
                    &err_inner.kind,
                    ExprKind::Call { callee, args }
                        if args.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Err")
                            )
                )
                .then_some(TY_UNIT)
            });
            eff_expected.and_then(|ok_ty| {
                let mut ret_ty = self.ret_ty;
                if let TypeKind::Enum(poll_et) = self.sema.types.get(ret_ty).clone()
                    && poll_et.variants.iter().any(|v| v.name == "Pending")
                    && let Some(ready_v) = poll_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ready" && v.fields.len() == 1)
                {
                    ret_ty = ready_v.fields[0].ty;
                }
                if let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() {
                    if let Some(err_v) = ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && !self
                            .sema
                            .box_inner_ty(err_v.fields[0].ty)
                            .is_some_and(|bi| {
                                matches!(self.sema.types.get(bi), TypeKind::DynTrait(_))
                            })
                        && {
                            let err_ty = err_v.fields[0].ty;
                            let is_collect_or_closure_call = matches!(
                                &inner.kind,
                                ExprKind::MethodCall(__mc)
                                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); (method == "collect" && args.is_empty())
                                        || args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. })) }) || matches!(
                                &inner.kind,
                                ExprKind::Call { args, .. }
                                    if args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                            );
                            let has_call_closure_arg = match &inner.kind {
                                ExprKind::MethodCall(_) | ExprKind::Call { .. } => {
                                    let args = match &inner.kind {
                                        ExprKind::MethodCall(mc) => mc.args.as_slice(),
                                        ExprKind::Call { args, .. } => args.as_slice(),
                                        _ => unreachable!(),
                                    };
                                    args.iter().any(|a| {
                                        if let ExprKind::Closure { body, .. } = &a.kind {
                                            let mut cur = body.as_ref();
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
                                                ExprKind::MethodCall(_)
                                            ) || matches!(
                                                &cur.kind,
                                                ExprKind::Call { callee, .. }
                                                    if !matches!(
                                                        &callee.kind,
                                                        ExprKind::Path { segs, .. }
                                                            if matches!(
                                                                segs.last().map(String::as_str),
                                                                Some("Ok" | "Err")
                                                            )
                                                    )
                                            )
                                        } else {
                                            false
                                        }
                                    })
                                }
                                _ => false,
                            };
                            let err_is_catchall = is_collect_or_closure_call
                                && self.sema.core_trait_id("convert", "From").is_some_and(|ftid| {
                                    self.sema.sync_trait_impl_index();
                                    let idxs = self
                                        .sema
                                        .trait_impls_by_trait
                                        .get(&ftid)
                                        .cloned()
                                        .unwrap_or_default();
                                    idxs.into_iter().any(|idx| {
                                        let (is_matching_from, target_te, ti_mod) = {
                                            let ti = &self.sema.trait_impls[idx];
                                            let is_blanket = ti.block.generics.len() == 1
                                                && matches!(
                                                    ti.block
                                                        .trait_path
                                                        .as_ref()
                                                        .and_then(|(_, a)| a.first()),
                                                    Some(GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Path { segs, args },
                                                        ..
                                                    })) if segs.len() == 1
                                                        && args.is_empty()
                                                        && matches!(
                                                            ti.block.generics.first(),
                                                            Some(GenericParam::Type(__tp))
                                                                if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                                );
                                            let is_concrete_from = has_call_closure_arg
                                                && ti.block.generics.is_empty()
                                                && ti.resolved_target == Some(err_ty);
                                            (
                                                is_blanket || is_concrete_from,
                                                ti.block.target.clone(),
                                                ti.mod_id,
                                            )
                                        };
                                        is_matching_from
                                            && (self.sema.trait_impls[idx].resolved_target
                                                == Some(err_ty)
                                                || self
                                                    .sema
                                                    .resolve_type(&target_te, ti_mod, None)
                                                    .ok()
                                                    == Some(err_ty))
                                    })
                                });
                            !err_is_catchall
                        }
                        && !matches!(
                            &inner.kind,
                            ExprKind::Field {
                                base,
                                field: FieldName::Named(fnm),
                            } if fnm == "await"
                                && (matches!(
                                    &base.kind,
                                    ExprKind::Call { args, .. }
                                        if args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                                ) || matches!(
                                    &base.kind,
                                    ExprKind::MethodCall(mc)
                                        if mc.args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                                ))
                        )
                        && let Some(res_gid) = self.sema.core_result_gid()
                    {
                        let err_ty_hint = if let ExprKind::Call { callee, args } = &err_inner.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, .. } = &callee.kind
                            && segs.last().map(String::as_str) == Some("Err")
                        {
                            self.quick_infer_expr_ty(&args[0])
                                .or_else(|| {
                                    self.infer_generic_enum_from_target(
                                        &args[0],
                                        err_v.fields[0].ty,
                                    )
                                })
                                .unwrap_or(err_v.fields[0].ty)
                        } else if let ExprKind::MethodCall(__mc) = &inner.kind && let MethodCallExpr {
                            receiver: col_recv,
                            method: col_m,
                            args: col_args,
                            ..
                        } = __mc.as_ref()
                            && col_m == "collect"
                            && col_args.is_empty()
                            && let Some(item_ty) = self.infer_for_iter_elem_ty(col_recv, false)
                            && let TypeKind::Enum(item_et) = self.sema.types.get(item_ty)
                            && let Some(inner_ev) = item_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            inner_ev.fields[0].ty
                        } else {
                            err_v.fields[0].ty
                        };
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty_hint)],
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
                    && !matches!(
                        &inner.kind,
                        ExprKind::Field {
                            field: FieldName::Named(fnm),
                            ..
                        } if fnm == "await"
                    )
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let err_ty_hint = if let ExprKind::Call { callee, args } = &err_inner.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Err")
                    {
                        self.quick_infer_expr_ty(&args[0])
                            .or(self.provisional_result_err)
                            .unwrap_or(TY_UNIT)
                    } else {
                        self.provisional_result_err.unwrap_or(TY_UNIT)
                    };
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty_hint)],
                            span,
                        )
                        .ok();
                }
                None
            })
        };
        if inner_exp.is_none() {
            let keep_prev_ok = self.nom_parser_ie.is_some()
                || matches!(
                    &inner.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); method == "parse_terminated" && ty_args.is_empty() })
                || (prev_try_ok.is_some()
                    && matches!(
                        &inner.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); !matches!(
                                method.as_str(),
                                "or_raise"
                                    | "or_error"
                                    | "map_err"
                                    | "with_context"
                                    | "ok_or_else"
                            ) && args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. })) }));
            self.try_ok_hint = expected.or_else(|| keep_prev_ok.then_some(prev_try_ok).flatten());
        } else {
            self.try_ok_hint = None;
        }
        let mut err_yeet_inner = inner;
        while let ExprKind::Block { block, .. } = &err_yeet_inner.kind
            && block.stmts.is_empty()
            && let Some(t) = block.tail.as_deref()
        {
            err_yeet_inner = t;
        }
        if let ExprKind::Call { callee, args } = &err_yeet_inner.kind
            && args.len() == 1
            && matches!(&args[0].kind, ExprKind::Tuple(es) if es.is_empty())
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && segs.len() == 5
            && segs[0].is_empty()
            && segs[1] == "core"
            && segs[2] == "result"
            && segs[3] == "Result"
        {
            let eff_ret_ty = if self.is_inferring_ret && self.ret_ty == TY_UNIT {
                self.provisional_try_ret.or(self.inferred_ret)
            } else {
                Some(self.ret_ty)
            };
            if let Some(rt) = eff_ret_ty
                && let TypeKind::Enum(ret_et) = self.sema.types.get(rt).clone()
                && let Some((r_none_idx, r_none_disc)) = ret_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "None" && v.fields.is_empty())
                    .map(|(i, v)| (i, v.discriminant))
            {
                let ret_val = HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: r_none_idx,
                        discriminant: r_none_disc,
                        fields: Vec::new(),
                    })),
                    ty: rt,
                    span,
                };
                let early = if let Some(lbl) = self.try_block_label {
                    HirExpr {
                        kind: HirExprKind::Break {
                            label_id: lbl,
                            value: Some(Box::new(ret_val)),
                        },
                        ty: TY_NEVER,
                        span,
                    }
                } else {
                    HirExpr {
                        kind: HirExprKind::Return {
                            value: Some(Box::new(ret_val)),
                        },
                        ty: TY_NEVER,
                        span,
                    }
                };
                self.try_ok_hint = prev_try_ok;
                self.try_err_hint = prev_try_err;
                if set_try_csig {
                    self.expected_closure_sig = saved_try_csig;
                }
                return Ok(early);
            }
        }
        let inner_exp = if inner_exp.is_none()
            && super::super::ast_util::is_bare_none_path(inner)
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(opt_unit) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(TY_UNIT)], span)
        {
            Some(opt_unit)
        } else if inner_exp.is_none()
            && let ExprKind::Call { callee, args } = &err_yeet_inner.kind
            && args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && segs.len() == 5
            && segs[0].is_empty()
            && segs[1] == "core"
            && segs[2] == "result"
            && segs[3] == "Result"
            && let Some(rgid) = self.sema.core_result_gid()
            && let Some(infallible_ty) = self
                .sema
                .core_mod_id
                .and_then(|cm| self.sema.modules[cm].submodules.get("convert").copied())
                .and_then(|cvm| self.sema.modules[cvm].types.get("Infallible").copied())
            && let Some(err_ty) = self
                .quick_infer_expr_ty(&args[0])
                .or_else(|| self.check_expr(&args[0], None).ok().map(|h| h.ty))
            && let Ok(yeet_res_ty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(infallible_ty), MonoArg::Type(err_ty)],
                span,
            )
        {
            Some(yeet_res_ty)
        } else {
            inner_exp
        };
        let he_res = self.check_expr(inner, inner_exp);
        self.try_ok_hint = prev_try_ok;
        self.try_err_hint = prev_try_err;
        if set_try_csig {
            self.expected_closure_sig = saved_try_csig;
        }
        let he = he_res?;
        self.check_try_on_hir(he, span)
    }

    pub(crate) fn check_try_on_hir(
        &mut self,
        he: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let ety = he.ty;
        let TypeKind::Enum(et) = self.sema.types.get(ety).clone() else {
            if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
                return Ok(desugared);
            }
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
                    let prev_err_opt = self.provisional_result_err.or_else(|| {
                        let pt = self.provisional_try_ret?;
                        if let TypeKind::Enum(pet) = self.sema.types.get(pt) {
                            pet.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    });
                    if let Some(prev_err) = prev_err_opt
                        && prev_err != err_ty
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                        && self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                prev_err,
                                "from",
                                Some(from_tid),
                                &[err_ty],
                            )
                            .is_none()
                        && self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                err_ty,
                                "from",
                                Some(from_tid),
                                &[prev_err],
                            )
                            .is_some()
                    {
                        self.provisional_result_err = Some(err_ty);
                        self.rpit_needs_recheck = true;
                    }
                    let base_ret = if (self.provisional_result_ok.is_some()
                        || self.provisional_result_err.is_some())
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(comb) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![
                                MonoArg::Type(self.provisional_result_ok.unwrap_or(ok_ty)),
                                MonoArg::Type(self.provisional_result_err.unwrap_or(err_ty)),
                            ],
                            span,
                        ) {
                        comb
                    } else {
                        ety
                    };
                    let want_poll = self.partial_rpit_ret.as_ref().is_some_and(|(_, te, _)| {
                    matches!(
                        &te.kind,
                        TypeExprKind::Path { segs, args }
                            if args.len() == 1 && segs.last().map(String::as_str) == Some("Poll")
                    )
                });
                    let eff_ret = if want_poll
                        && let Some(pgid) = self.sema.core_poll_gid()
                        && let Ok(pty) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(base_ret)],
                            span,
                        ) {
                        pty
                    } else {
                        base_ret
                    };
                    if self.provisional_result_ok.is_some()
                        || self.provisional_result_err.is_some()
                        || want_poll
                    {
                        self.provisional_try_ret = Some(eff_ret);
                        eff_ret
                    } else {
                        self.provisional_try_ret.get_or_insert(eff_ret);
                        eff_ret
                    }
                } else {
                    self.inferred_ret.unwrap_or(self.ret_ty)
                };
            let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() else {
                if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
                    return Ok(desugared);
                }
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "the `?` operator can only be used in a function that returns `Result`, found `{}`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            // Support `?` on `Result` inside functions returning `Result<_, E>`,
            // `Poll<Result<_, E>>`, or `Poll<Option<Result<_, E>>>`.
            let (ret_err_ty, wrap_poll_opt) = if let Some((ret_err_idx, ret_err_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            {
                (
                    ret_err_info.fields[0].ty,
                    (None, None, ret_ty, ret_err_idx, ret_err_info.discriminant),
                )
            } else if let Some((ready_idx, ready_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "Ready" && v.fields.len() == 1)
            {
                let ready_ty = ready_info.fields[0].ty;
                let ready_disc = ready_info.discriminant;
                if let TypeKind::Enum(inner_et) = self.sema.types.get(ready_ty).clone()
                    && let Some((ei, ev)) = inner_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                {
                    (
                        ev.fields[0].ty,
                        (
                            Some((ready_idx, ready_disc)),
                            None,
                            ready_ty,
                            ei,
                            ev.discriminant,
                        ),
                    )
                } else if let TypeKind::Enum(opt_et) = self.sema.types.get(ready_ty).clone()
                    && let Some((si, sv)) = opt_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                    && let res_inner_ty = sv.fields[0].ty
                    && let TypeKind::Enum(res_et) = self.sema.types.get(res_inner_ty).clone()
                    && let Some((ei, ev)) = res_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                {
                    (
                        ev.fields[0].ty,
                        (
                            Some((ready_idx, ready_disc)),
                            Some((ready_ty, si, sv.discriminant)),
                            res_inner_ty,
                            ei,
                            ev.discriminant,
                        ),
                    )
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "return type `{}` has no `Err` variant for `?`",
                            self.sema.types.type_name(ret_ty)
                        ),
                    ));
                }
            } else {
                if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
                    return Ok(desugared);
                }
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "return type `{}` has no `Err` variant for `?`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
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
            let (poll_wrap, opt_wrap, res_ty, ret_err_idx, ret_err_disc) = wrap_poll_opt;
            let mut ret_expr_val = HirExpr {
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: ret_err_idx,
                    discriminant: ret_err_disc,
                    fields: vec![(0, err_val)],
                })),
                ty: res_ty,
                span,
            };
            if let Some((opt_ty, some_idx, some_disc)) = opt_wrap {
                ret_expr_val = HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: some_idx,
                        discriminant: some_disc,
                        fields: vec![(0, ret_expr_val)],
                    })),
                    ty: opt_ty,
                    span,
                };
            }
            if let Some((ready_idx, ready_disc)) = poll_wrap {
                ret_expr_val = HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: ready_idx,
                        discriminant: ready_disc,
                        fields: vec![(0, ret_expr_val)],
                    })),
                    ty: ret_ty,
                    span,
                };
            }
            let ret_err = HirExpr {
                kind: if let Some(lid) = self.try_block_label {
                    HirExprKind::Break {
                        label_id: lid,
                        value: Some(Box::new(ret_expr_val)),
                    }
                } else {
                    HirExprKind::Return {
                        value: Some(Box::new(ret_expr_val)),
                    }
                },
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
                    drop_before_else: false,
                    scrutinee: Box::new(he),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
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
                                })),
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
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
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
                                })),
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: ret_err,
                            span,
                        },
                    ],
                })),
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
            let none_val = HirExpr {
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: ret_none_idx,
                    discriminant: ret_none_info.discriminant,
                    fields: Vec::new(),
                })),
                ty: ret_ty,
                span,
            };
            let ret_none = HirExpr {
                kind: if let Some(lid) = self.try_block_label {
                    HirExprKind::Break {
                        label_id: lid,
                        value: Some(Box::new(none_val)),
                    }
                } else {
                    HirExprKind::Return {
                        value: Some(Box::new(none_val)),
                    }
                },
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
                    drop_before_else: false,
                    scrutinee: Box::new(he),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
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
                                })),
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
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                    variant_idx: none_idx,
                                    discriminant: none_info.discriminant,
                                    fields: Vec::new(),
                                })),
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: ret_none,
                            span,
                        },
                    ],
                })),
                ty: some_ty,
                span,
            });
        }

        // Support `?` on `Poll<Result<T, E>>` -> `Poll<T>` and
        // `Poll<Option<Result<T, E>>>` -> `Poll<Option<T>>` (`core::task::Poll` `Try` impls).
        let ready_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Ready" && v.fields.len() == 1);
        let pending_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Pending" && v.fields.is_empty());
        if let (Some((ready_idx, ready_info)), Some((pending_idx, pending_info))) =
            (ready_v, pending_v)
            && let Some(poll_gid) = self.sema.core_poll_gid()
        {
            let ready_ty = ready_info.fields[0].ty;
            let poll_inner = if let TypeKind::Enum(res_et) = self.sema.types.get(ready_ty).clone()
                && let Some((ok_idx, ok_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1)
                && let Some((err_idx, err_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            {
                Some((
                    None,
                    ready_ty,
                    ok_idx,
                    ok_v.discriminant,
                    ok_v.fields[0].ty,
                    err_idx,
                    err_v.discriminant,
                    err_v.fields[0].ty,
                ))
            } else if let TypeKind::Enum(opt_et) = self.sema.types.get(ready_ty).clone()
                && let Some((some_idx, some_v)) = opt_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                && let Some((none_idx, none_v)) = opt_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "None" && v.fields.is_empty())
                && let res_ty = some_v.fields[0].ty
                && let TypeKind::Enum(res_et) = self.sema.types.get(res_ty).clone()
                && let Some((ok_idx, ok_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1)
                && let Some((err_idx, err_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            {
                Some((
                    Some((some_idx, some_v.discriminant, none_idx, none_v.discriminant)),
                    res_ty,
                    ok_idx,
                    ok_v.discriminant,
                    ok_v.fields[0].ty,
                    err_idx,
                    err_v.discriminant,
                    err_v.fields[0].ty,
                ))
            } else {
                None
            };
            if let Some((opt_info, res_ty, ok_idx, ok_disc, ok_ty, err_idx, err_disc, err_ty)) =
                poll_inner
            {
                let ret_ty = if self.is_inferring_ret
                    && self.inferred_ret.is_none()
                    && self.ret_ty == TY_UNIT
                {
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
                            "the `?` operator on `Poll` requires returning `Poll<Result<..>>` or `Result<..>`, found `{}`",
                            self.sema.types.type_name(ret_ty)
                        ),
                    ));
                };
                let (ret_err_ty, wrap_poll_opt) = if let Some((ret_err_idx, ret_err_info)) = ret_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                {
                    (
                        ret_err_info.fields[0].ty,
                        (None, None, ret_ty, ret_err_idx, ret_err_info.discriminant),
                    )
                } else if let Some((ret_ready_idx, ret_ready_info)) = ret_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ready" && v.fields.len() == 1)
                {
                    let ret_ready_ty = ret_ready_info.fields[0].ty;
                    let ret_ready_disc = ret_ready_info.discriminant;
                    if let TypeKind::Enum(inner_et) = self.sema.types.get(ret_ready_ty).clone()
                        && let Some((ei, ev)) = inner_et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                    {
                        (
                            ev.fields[0].ty,
                            (
                                Some((ret_ready_idx, ret_ready_disc)),
                                None,
                                ret_ready_ty,
                                ei,
                                ev.discriminant,
                            ),
                        )
                    } else if let TypeKind::Enum(opt_et) = self.sema.types.get(ret_ready_ty).clone()
                        && let Some((si, sv)) = opt_et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                        && let res_inner_ty = sv.fields[0].ty
                        && let TypeKind::Enum(res_et) = self.sema.types.get(res_inner_ty).clone()
                        && let Some((ei, ev)) = res_et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                    {
                        (
                            ev.fields[0].ty,
                            (
                                Some((ret_ready_idx, ret_ready_disc)),
                                Some((ret_ready_ty, si, sv.discriminant)),
                                res_inner_ty,
                                ei,
                                ev.discriminant,
                            ),
                        )
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "return type `{}` has no `Err` variant for `?`",
                                self.sema.types.type_name(ret_ty)
                            ),
                        ));
                    }
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "return type `{}` has no `Err` variant for `?`",
                            self.sema.types.type_name(ret_ty)
                        ),
                    ));
                };
                let (out_inner_ty, out_opt_meta) = if opt_info.is_some() {
                    let ogid = self.sema.core_option_gid().ok_or_else(|| {
                        RustError::new(Phase::Sema, span, "missing core::option::Option")
                    })?;
                    let oty = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(ok_ty)],
                        span,
                    )?;
                    let TypeKind::Enum(oet) = self.sema.types.get(oty).clone() else {
                        unreachable!();
                    };
                    let (osi, osd) = oet
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Some")
                        .map(|(i, v)| (i, v.discriminant))
                        .unwrap();
                    let (oni, ond) = oet
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "None")
                        .map(|(i, v)| (i, v.discriminant))
                        .unwrap();
                    (oty, Some((osi, osd, oni, ond)))
                } else {
                    (ok_ty, None)
                };
                let out_ty = self.sema.instantiate_generic_type_mono(
                    poll_gid,
                    vec![MonoArg::Type(out_inner_ty)],
                    span,
                )?;
                let TypeKind::Enum(out_et) = self.sema.types.get(out_ty).clone() else {
                    unreachable!();
                };
                let (out_ready_idx, out_ready_disc) = out_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ready")
                    .map(|(i, v)| (i, v.discriminant))
                    .unwrap();
                let (out_pend_idx, out_pend_disc) = out_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Pending")
                    .map(|(i, v)| (i, v.discriminant))
                    .unwrap();

                let ok_lid = self.alloc_local(String::from("__try_ok"), ok_ty, false, false, span);
                let err_lid =
                    self.alloc_local(String::from("__try_err"), err_ty, false, false, span);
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
                let (poll_wrap, opt_wrap, ret_res_ty, ret_err_idx, ret_err_disc) = wrap_poll_opt;
                let mut ret_expr_val = HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: ret_err_idx,
                        discriminant: ret_err_disc,
                        fields: vec![(0, err_val)],
                    })),
                    ty: ret_res_ty,
                    span,
                };
                if let Some((opt_ty, some_idx, some_disc)) = opt_wrap {
                    ret_expr_val = HirExpr {
                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                            variant_idx: some_idx,
                            discriminant: some_disc,
                            fields: vec![(0, ret_expr_val)],
                        })),
                        ty: opt_ty,
                        span,
                    };
                }
                if let Some((r_idx, r_disc)) = poll_wrap {
                    ret_expr_val = HirExpr {
                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                            variant_idx: r_idx,
                            discriminant: r_disc,
                            fields: vec![(0, ret_expr_val)],
                        })),
                        ty: ret_ty,
                        span,
                    };
                }
                let ret_err = HirExpr {
                    kind: HirExprKind::Return {
                        value: Some(Box::new(ret_expr_val)),
                    },
                    ty: TY_NEVER,
                    span,
                };
                let ok_val = HirExpr {
                    kind: HirExprKind::Local(ok_lid),
                    ty: ok_ty,
                    span,
                };
                let ready_ok_payload = if let Some((osi, osd, _, _)) = out_opt_meta {
                    HirExpr {
                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                            variant_idx: osi,
                            discriminant: osd,
                            fields: vec![(0, ok_val)],
                        })),
                        ty: out_inner_ty,
                        span,
                    }
                } else {
                    ok_val
                };
                let ready_ok_expr = HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: out_ready_idx,
                        discriminant: out_ready_disc,
                        fields: vec![(0, ready_ok_payload)],
                    })),
                    ty: out_ty,
                    span,
                };
                let res_lid =
                    self.alloc_local(String::from("__try_poll_res"), res_ty, false, false, span);
                let res_match = HirExpr {
                    kind: HirExprKind::Match(Box::new(HirMatch {
                        drop_before_else: false,
                        scrutinee: Box::new(HirExpr {
                            kind: HirExprKind::Local(res_lid),
                            ty: res_ty,
                            span,
                        }),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                        variant_idx: ok_idx,
                                        discriminant: ok_disc,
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
                                    })),
                                    ty: res_ty,
                                    span,
                                },
                                guard: None,
                                body: ready_ok_expr,
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                        variant_idx: err_idx,
                                        discriminant: err_disc,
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
                                    })),
                                    ty: res_ty,
                                    span,
                                },
                                guard: None,
                                body: ret_err,
                                span,
                            },
                        ],
                    })),
                    ty: out_ty,
                    span,
                };
                let (ready_bind_lid, ready_arm_body) =
                    if let (Some((si, sd, ni, nd)), Some((_, _, oni, ond))) =
                        (opt_info, out_opt_meta)
                    {
                        let opt_lid = self.alloc_local(
                            String::from("__try_poll_opt"),
                            ready_ty,
                            false,
                            false,
                            span,
                        );
                        let ready_none_expr = HirExpr {
                            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                variant_idx: out_ready_idx,
                                discriminant: out_ready_disc,
                                fields: vec![(
                                    0,
                                    HirExpr {
                                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                            variant_idx: oni,
                                            discriminant: ond,
                                            fields: Vec::new(),
                                        })),
                                        ty: out_inner_ty,
                                        span,
                                    },
                                )],
                            })),
                            ty: out_ty,
                            span,
                        };
                        let opt_match = HirExpr {
                            kind: HirExprKind::Match(Box::new(HirMatch {
                                drop_before_else: false,
                                scrutinee: Box::new(HirExpr {
                                    kind: HirExprKind::Local(opt_lid),
                                    ty: ready_ty,
                                    span,
                                }),
                                arms: vec![
                                    HirMatchArm {
                                        pat: HirPat {
                                            kind: HirPatKind::EnumVariant(Box::new(
                                                HirEnumVariantPat {
                                                    variant_idx: si,
                                                    discriminant: sd,
                                                    fields: vec![(
                                                        0,
                                                        HirPat {
                                                            kind: HirPatKind::Binding {
                                                                local: res_lid,
                                                                by_ref: false,
                                                                subpat: None,
                                                            },
                                                            ty: res_ty,
                                                            span,
                                                        },
                                                    )],
                                                },
                                            )),
                                            ty: ready_ty,
                                            span,
                                        },
                                        guard: None,
                                        body: res_match,
                                        span,
                                    },
                                    HirMatchArm {
                                        pat: HirPat {
                                            kind: HirPatKind::EnumVariant(Box::new(
                                                HirEnumVariantPat {
                                                    variant_idx: ni,
                                                    discriminant: nd,
                                                    fields: Vec::new(),
                                                },
                                            )),
                                            ty: ready_ty,
                                            span,
                                        },
                                        guard: None,
                                        body: ready_none_expr,
                                        span,
                                    },
                                ],
                            })),
                            ty: out_ty,
                            span,
                        };
                        (opt_lid, opt_match)
                    } else {
                        (res_lid, res_match)
                    };
                let pending_expr = HirExpr {
                    kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                        variant_idx: out_pend_idx,
                        discriminant: out_pend_disc,
                        fields: Vec::new(),
                    })),
                    ty: out_ty,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Match(Box::new(HirMatch {
                        drop_before_else: false,
                        scrutinee: Box::new(he),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                        variant_idx: ready_idx,
                                        discriminant: ready_info.discriminant,
                                        fields: vec![(
                                            0,
                                            HirPat {
                                                kind: HirPatKind::Binding {
                                                    local: ready_bind_lid,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                ty: ready_ty,
                                                span,
                                            },
                                        )],
                                    })),
                                    ty: ety,
                                    span,
                                },
                                guard: None,
                                body: ready_arm_body,
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                        variant_idx: pending_idx,
                                        discriminant: pending_info.discriminant,
                                        fields: Vec::new(),
                                    })),
                                    ty: ety,
                                    span,
                                },
                                guard: None,
                                body: pending_expr,
                                span,
                            },
                        ],
                    })),
                    ty: out_ty,
                    span,
                });
            }
        }

        if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
            return Ok(desugared);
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

    pub(super) fn try_desugar_ops_try(
        &mut self,
        he: &HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let Some(cm) = self.sema.core_mod_id else {
            return Ok(None);
        };
        let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops") else {
            return Ok(None);
        };
        let Some(&try_tid) = self.sema.modules[ops_mod].traits.get("Try") else {
            return Ok(None);
        };
        let Some(&fr_tid) = self.sema.modules[ops_mod].traits.get("FromResidual") else {
            return Ok(None);
        };
        let ety = he.ty;
        let Some((br_impl_idx, br_subst, br_fdecl, br_fattrs, br_mod, br_file)) = self
            .sema
            .find_trait_impl_method(ety, "branch", Some(try_tid))
        else {
            return Ok(None);
        };
        let br_impl_gens = self.sema.trait_impls[br_impl_idx].block.generics.clone();
        let branch_call = self.call_generic_fn_or_method(
            MonoFnKey::TraitMethod {
                impl_idx: br_impl_idx,
                method_name: String::from("branch"),
            },
            br_mod,
            br_file,
            Some(ety),
            &br_impl_gens,
            Some(&br_subst),
            &br_fdecl,
            &br_fattrs,
            &[],
            Some((he.clone(), span)),
            &[],
            None,
            span,
        )?;
        let cf_ty = branch_call.ty;
        let TypeKind::Enum(cf_et) = self.sema.types.get(cf_ty).clone() else {
            return Ok(None);
        };
        let Some((cont_idx, cont_info)) = cf_et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Continue" && v.fields.len() == 1)
        else {
            return Ok(None);
        };
        let Some((brk_idx, brk_info)) = cf_et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Break" && v.fields.len() == 1)
        else {
            return Ok(None);
        };
        let out_ty = cont_info.fields[0].ty;
        let res_ty = brk_info.fields[0].ty;
        let ret_ty =
            if self.is_inferring_ret && self.inferred_ret.is_none() && self.ret_ty == TY_UNIT {
                self.provisional_try_ret.get_or_insert(ety);
                ety
            } else {
                self.inferred_ret.unwrap_or(self.ret_ty)
            };
        let Some((fr_impl_idx, fr_subst, fr_fdecl, fr_fattrs, fr_mod, fr_file)) = self
            .sema
            .find_trait_impl_method_with_trait_args(
                ret_ty,
                "from_residual",
                Some(fr_tid),
                &[res_ty],
            )
            .or_else(|| {
                self.sema
                    .find_trait_impl_method(ret_ty, "from_residual", Some(fr_tid))
            })
        else {
            return Ok(None);
        };
        let fr_impl_gens = self.sema.trait_impls[fr_impl_idx].block.generics.clone();
        let mut fr_mono_args = Vec::new();
        for gp in &fr_impl_gens {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    if let Some(&t) = fr_subst.types.get(name) {
                        fr_mono_args.push(MonoArg::Type(t));
                    }
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    if let Some(&(v, _)) = fr_subst.consts.get(name) {
                        fr_mono_args.push(MonoArg::Const(v));
                    }
                }
            }
        }
        let fr_fid = self.sema.instantiate_mono_fn(
            MonoFnKey::TraitMethod {
                impl_idx: fr_impl_idx,
                method_name: String::from("from_residual"),
            },
            fr_mono_args,
            fr_mod,
            fr_file,
            Some(ret_ty),
            &fr_fdecl,
            &fr_fattrs,
            fr_subst,
            span,
        )?;
        let fr_sig = self.sema.fn_sigs[fr_fid.0 as usize].clone();
        if fr_sig.params.len() != 1 {
            return Ok(None);
        }
        let cont_lid = self.alloc_local(String::from("__try_cont"), out_ty, false, false, span);
        let brk_lid = self.alloc_local(String::from("__try_brk"), res_ty, false, false, span);
        let brk_local = HirExpr {
            kind: HirExprKind::Local(brk_lid),
            ty: res_ty,
            span,
        };
        let coerced_res = self.coerce_expr(brk_local, fr_sig.params[0])?;
        let fr_call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fr_fid,
                args: vec![coerced_res],
            },
            ty: fr_sig.ret,
            span,
        };
        let ret_brk = HirExpr {
            kind: if let Some(lid) = self.try_block_label {
                HirExprKind::Break {
                    label_id: lid,
                    value: Some(Box::new(fr_call)),
                }
            } else {
                HirExprKind::Return {
                    value: Some(Box::new(fr_call)),
                }
            },
            ty: TY_NEVER,
            span,
        };
        let out_is_uninhabited =
            matches!(self.sema.types.get(out_ty), TypeKind::Enum(e) if e.variants.is_empty());
        let match_ty = if out_is_uninhabited { TY_NEVER } else { out_ty };
        let cont_body = if out_is_uninhabited {
            HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
                    drop_before_else: false,
                    scrutinee: Box::new(HirExpr {
                        kind: HirExprKind::Local(cont_lid),
                        ty: out_ty,
                        span,
                    }),
                    arms: Vec::new(),
                })),
                ty: TY_NEVER,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Local(cont_lid),
                ty: out_ty,
                span,
            }
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::Match(Box::new(HirMatch {
                drop_before_else: false,
                scrutinee: Box::new(branch_call),
                arms: vec![
                    HirMatchArm {
                        pat: HirPat {
                            kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                variant_idx: cont_idx,
                                discriminant: cont_info.discriminant,
                                fields: vec![(
                                    0,
                                    HirPat {
                                        kind: HirPatKind::Binding {
                                            local: cont_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: out_ty,
                                        span,
                                    },
                                )],
                            })),
                            ty: cf_ty,
                            span,
                        },
                        guard: None,
                        body: cont_body,
                        span,
                    },
                    HirMatchArm {
                        pat: HirPat {
                            kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                variant_idx: brk_idx,
                                discriminant: brk_info.discriminant,
                                fields: vec![(
                                    0,
                                    HirPat {
                                        kind: HirPatKind::Binding {
                                            local: brk_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: res_ty,
                                        span,
                                    },
                                )],
                            })),
                            ty: cf_ty,
                            span,
                        },
                        guard: None,
                        body: ret_brk,
                        span,
                    },
                ],
            })),
            ty: match_ty,
            span,
        }))
    }

    pub(super) fn infer_generic_enum_from_target(
        &mut self,
        expr: &Expr,
        target_ty: TypeId,
    ) -> Option<TypeId> {
        let arg_gid = match &expr.kind {
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
                {
                    self.sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        .map(|(g, _)| self.unwrap_generic_type_alias(g))
                }
                _ => None,
            },
            ExprKind::Path { segs, args: __pa }
                if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
            {
                self.sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                    .map(|(g, _)| self.unwrap_generic_type_alias(g))
            }
            ExprKind::StructLit(__sl)
                if let StructLitExpr { path, ty_args, .. } = __sl.as_ref()
                    && ty_args.is_empty() =>
            {
                self.sema
                    .resolve_generic_enum_variant_path(path, self.mod_id)
                    .map(|(g, _)| self.unwrap_generic_type_alias(g))
            }
            _ => None,
        }?;
        if self
            .sema
            .mono_type_origin
            .get(&target_ty)
            .is_some_and(|(tg, _)| *tg == arg_gid)
        {
            return Some(target_ty);
        }
        let from_tid = self.sema.core_trait_id("convert", "From")?;
        self.sema.sync_trait_impl_index();
        let cand_idxs = self.sema.collect_trait_impl_candidates(from_tid, target_ty);
        for idx in cand_idxs {
            let (imp_mod, imp_gens, imp_target, src_te) = {
                let imp = &self.sema.trait_impls[idx];
                let Some((_, targs)) = &imp.block.trait_path else {
                    continue;
                };
                let Some(GenericArg::Type(ste)) = targs.first() else {
                    continue;
                };
                (
                    imp.mod_id,
                    imp.block.generics.clone(),
                    imp.block.target.clone(),
                    ste.clone(),
                )
            };
            let TypeExprKind::Path { segs: ssegs, .. } = &src_te.kind else {
                continue;
            };
            if self
                .sema
                .resolve_generic_type_path(ssegs, imp_mod)
                .map(|g| self.unwrap_generic_type_alias(g))
                != Some(arg_gid)
            {
                continue;
            }
            let mut inf_t = alloc::collections::BTreeMap::new();
            let mut inf_c = alloc::collections::BTreeMap::new();
            self.sema.unify_type_expr(
                &imp_target,
                target_ty,
                &imp_gens,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if (!inf_t.is_empty() || !inf_c.is_empty())
                && let Some(src_ty) =
                    self.try_resolve_under(&src_te, imp_mod, None, None, &inf_t, &inf_c)
            {
                return Some(src_ty);
            }
        }
        None
    }
}
