//! Unary operators, assignment, compound assignment, and `as` casts.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_unary_expr(
        &mut self,
        op: UnaryOp,
        inner: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        match op {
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
                let inner_exp = if let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        method, ty_args, ..
                    } = __mc.as_ref()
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
                    && let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        receiver: ur,
                        method: um,
                        ..
                    } = __mc.as_ref()
                    && matches!(um.as_str(), "unwrap" | "expect")
                    && matches!(
                        &ur.kind,
                        ExprKind::MethodCall(__mc)
                            if { let MethodCallExpr { method: dm, ty_args: dta, .. } = __mc.as_ref(); dm == "downcast" && dta.is_empty() })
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
                    && let ExprKind::MethodCall(__mc) = &inner.kind
                    && let MethodCallExpr {
                        receiver: ur,
                        method: um,
                        ..
                    } = __mc.as_ref()
                    && matches!(um.as_str(), "unwrap" | "expect")
                    && let ExprKind::MethodCall(__mc) = &ur.kind
                    && let MethodCallExpr {
                        method: am,
                        ty_args: ata,
                        ..
                    } = __mc.as_ref()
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
                    && matches!(inner.kind, ExprKind::Call { .. } | ExprKind::MethodCall(_))
                    && (self.expr_has_unbound_generic_ret(inner)
                        || matches!(
                            &inner.kind,
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { ty_args, .. } = __mc.as_ref(); ty_args.iter().any(|ga| {
                                    matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                }) }))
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
                let mutable = op == UnaryOp::RawAddrOfMut;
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
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                                    && ty_args.is_empty() })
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
                                        ExprKind::Path { segs, args: __pa }
                                            if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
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
                let mutable = op == UnaryOp::AddrOfMut;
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
                            inner.clone(),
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
                            op,
                            expr: Box::new(inner.clone()),
                        },
                        span,
                    };
                    let (cv, cty) =
                        self.sema
                            .eval_const_expr(&cexpr, expected, self.mod_id, self.self_ty)?;
                    let he = self.sema.const_val_to_hir(&cv, cty, span);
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
                        && let ExprKind::MethodCall(__mc) = &sub.kind
                        && let MethodCallExpr {
                            receiver: mrecv,
                            method: mm,
                            ty_args: mta,
                            ..
                        } = __mc.as_ref()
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
                                op,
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
                            && let Some(vgid) = self.sema.core_vec_gid()
                        {
                            let is_vec_block = matches!(
                                &inner.kind,
                                ExprKind::Block { block: vb, .. }
                                    if vb.tail.as_deref().is_some_and(|t| {
                                        super::super::is_var_path(t, "__vec_buf")
                                            || super::super::is_var_path(t, "__vec_lit")
                                            || super::super::is_var_path(t, "__v")
                                    })
                            );
                            let is_vec_collect = matches!(
                                &inner.kind,
                                ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                    method,
                                    ty_args,
                                    args,
                                    ..
                                } = __mc.as_ref(); method == "collect"
                                    && args.is_empty()
                                    && (ty_args.is_empty()
                                        || matches!(
                                            ty_args.first(),
                                            Some(GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs, args: pargs },
                                                ..
                                            })) if segs.last().map(String::as_str) == Some("Vec")
                                                && (pargs.is_empty()
                                                    || pargs.iter().any(|a| {
                                                        matches!(
                                                            a,
                                                            GenericArg::Type(t)
                                                                if type_expr_has_infer(t)
                                                        )
                                                    }))
                                        )) });
                            if is_vec_block || is_vec_collect {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem)],
                                        span,
                                    )
                                    .ok();
                            }
                        }
                        if let ExprKind::MethodCall(__mc) = &inner.kind
                            && let MethodCallExpr {
                                method, ty_args, ..
                            } = __mc.as_ref()
                            && method == "collect"
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args: pargs },
                                ..
                            })) = ty_args.first()
                            && pargs.iter().any(
                                |ga| matches!(ga, GenericArg::Type(te) if type_expr_has_infer(te)),
                            )
                            && let Some(raw_gid) =
                                self.sema.resolve_generic_type_path(segs, self.mod_id)
                            && let Some(coll_ty) =
                                crate::rust::sema::infer_cx::queries::solve_deref_target_adt(
                                    self, raw_gid, pargs, ei, span,
                                )
                        {
                            return Some(coll_ty);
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
                                        | ExprKind::MethodCall(_)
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
                    if let Some(exp_ty) = expected
                        && let Some(ei) = self.sema.types.deref_inner(exp_ty)
                        && let TypeKind::DynTrait(dt) = self.sema.types.get(ei).clone()
                        && dt.trait_id < self.sema.traits.len()
                    {
                        let inner_unwrapped = match &inner.kind {
                            ExprKind::Unary {
                                op: UnaryOp::Neg,
                                expr: sub,
                            } => sub.as_ref(),
                            _ => inner,
                        };
                        let is_float_opt = match &inner_unwrapped.kind {
                            ExprKind::IntLit { suffix: None, .. } => Some(false),
                            ExprKind::FloatLit(fl) if fl.suffix.is_none() => Some(true),
                            _ => None,
                        };
                        if let Some(is_float) = is_float_opt {
                            const INT_TYS: &[TypeId] = &[
                                TY_I8, TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE, TY_U8, TY_U16,
                                TY_U32, TY_U64, TY_U128, TY_USIZE,
                            ];
                            const FLOAT_TYS: &[TypeId] = &[TY_F32, TY_F64];
                            let tid = crate::rust::sema::TraitId(dt.trait_id as u32);
                            let prims = if is_float { FLOAT_TYS } else { INT_TYS };
                            let mut unique: Option<TypeId> = None;
                            let mut multi = false;
                            for &pt in prims {
                                if self
                                    .sema
                                    .type_implements_trait_with_args(pt, tid, &dt.type_args)
                                {
                                    if unique.is_some() {
                                        multi = true;
                                        break;
                                    }
                                    unique = Some(pt);
                                }
                            }
                            if !multi && let Some(ut) = unique {
                                return Some(ut);
                            }
                        }
                    }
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
                            ExprKind::MethodCall(__mc) => {
                                let MethodCallExpr {
                                    method,
                                    ty_args,
                                    args: margs,
                                    ..
                                } = __mc.as_ref();
                                method == "as_ref" && ty_args.is_empty() && margs.is_empty()
                            }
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
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                                    && ty_args.is_empty() })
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
                                        ExprKind::Path { segs, args: __pa }
                                            if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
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
                            op,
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
                    && let Some(promoted) = self.sema.promote_ref(&hi, ref_ty, self.file, span)
                {
                    promoted
                } else {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op,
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
        }
    }

    pub(super) fn check_assign_expr(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        if self.is_destructuring_lhs(lhs) {
            return self.check_destructuring_assign(lhs, rhs, span);
        }
        if let ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: ptr_sub,
        } = &lhs.kind
            && (matches!(
                &ptr_sub.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method, ty_args, .. } = __mc.as_ref(); matches!(method.as_str(), "cast" | "as_ptr" | "as_mut_ptr")
                        && ty_args.is_empty() })
                || matches!(
                    &ptr_sub.kind,
                    ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                )
                || (self.expr_has_unbound_generic_ret(ptr_sub)
                    && !is_bare_none_path(rhs)
                    && !is_untyped_int_expr(rhs)
                    && !is_untyped_float_expr(rhs)))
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
                    d.resolved_ty.is_none() && Some(d.container_gid) == self.sema.core_option_gid()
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

    pub(super) fn check_compound_assign_expr(
        &mut self,
        op: BinOpKind,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let hl = self.check_mut_place_expr(lhs)?;
        self.check_assign_mutability(&hl, true, span)?;
        let rhs_is_ref = matches!(
            rhs.kind,
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                ..
            }
        );
        let r_exp =
            if matches!(op, BinOpKind::Shl | BinOpKind::Shr) && self.sema.types.is_numeric(hl.ty) {
                None
            } else if !self.sema.types.is_numeric(hl.ty) && hl.ty != TY_BOOL {
                let same_generic_ctor =
                    self.sema
                        .mono_type_origin
                        .get(&hl.ty)
                        .is_some_and(|&(lgid, _)| {
                            let rhs_segs: Option<&[String]> = match &rhs.kind {
                                ExprKind::Call { callee, .. } => match &callee.kind {
                                    ExprKind::Path { segs, args: __pa }
                                        if __pa.parent_ty_args().is_empty()
                                            && __pa.ty_args().is_empty() =>
                                    {
                                        Some(segs.as_slice())
                                    }
                                    _ => None,
                                },
                                ExprKind::StructLit(__sl)
                                    if let StructLitExpr { path, ty_args, .. } = __sl.as_ref()
                                        && ty_args.is_empty() =>
                                {
                                    Some(path.as_slice())
                                }
                                _ => None,
                            };
                            rhs_segs.is_some_and(|s| {
                                self.sema.resolve_generic_type_path(s, self.mod_id) == Some(lgid)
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
                            |this: &mut Self, imp_sub: &SubstEnv, fdecl: &FnDecl, fn_mod: usize| {
                                let FnParam::Typed { ty: p1_te, .. } = fdecl.params.get(1)? else {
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
                        let first_ty = self.sema.find_trait_impl_method(hl.ty, mn, req_t).and_then(
                            |(_, imp_sub, fdecl, _, fn_mod, _)| {
                                resolve_p1(self, &imp_sub, &fdecl, fn_mod)
                            },
                        );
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
                                            &target_te, hl.ty, &generics, &mut inf_t, &mut inf_c,
                                            imp_mod, None,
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
                } else if expr_needs_inference_hint(rhs) || self.expr_has_unbound_generic_ret(rhs) {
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
                                let FnParam::Typed { ty: p1_te, .. } = fdecl.params.get(1)? else {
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
                self.try_dispatch_compound_assign_trait(op, hl.clone(), hr.clone(), span)?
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
                op,
                lhs: Box::new(hl),
                rhs: Box::new(hr),
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn check_cast_expr(
        &mut self,
        inner: &Expr,
        ty: &TypeExpr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let mut cast_iter_item_hint: Option<TypeId> = None;
        let pre_target = if !type_expr_has_infer(ty) {
            self.sema.resolve_type(ty, self.mod_id, self.self_ty).ok()
        } else if let TypeExprKind::Path { segs, args: targs } = &ty.kind
            && targs.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind: TypeExprKind::DynTrait(__dt),
                ..
            }) = &targs[0]
            && let DynTraitTypeExpr {
                path: dpath,
                args: dargs,
                assoc_bindings,
                fn_bound: None,
            } = __dt.as_ref()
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
            let dt_ty = self
                .sema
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
                    && (expr_is_closure_like(inner) || matches!(inner.kind, ExprKind::Path { .. })))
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
                    && (matches!(ty.kind, TypeExprKind::FnPtr(_))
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
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method, ty_args, args: ma, .. } = __mc.as_ref(); method == "collect"
                                    && ty_args.is_empty()
                                    && ma.is_empty() }) =>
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
                .replace(super::super::PendingArgHint::IterItem(item_ty));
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
                    TypeKind::Ref { inner: ri, .. } => match self.sema.types.get(ri).clone() {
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
                    },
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
        ) && let Some(coerced) = self.try_coerce_box(hi.clone(), si, target, ti, true, span)?
        {
            return Ok(coerced);
        }
        // `Arc<Concrete>` / `Rc<Concrete>` / `Weak<Concrete>` as unsized / supertrait.
        if let (Some((sgid, _)), Some((tgid, _))) = (
            self.sema.mono_type_origin.get(&hi.ty).cloned(),
            self.sema.mono_type_origin.get(&target).cloned(),
        ) && sgid == tgid
            && ((self.sema.rc_inner_ty(hi.ty).is_some() && self.sema.rc_inner_ty(target).is_some())
                || (self.sema.weak_inner_ty(hi.ty).is_some()
                    && self.sema.weak_inner_ty(target).is_some()))
            && let Some(coerced) = self.try_coerce_rc_arc(hi.clone(), target, span)?
        {
            return Ok(coerced);
        }
        // `Pin<Box<Concrete>>` as `Pin<Box<dyn Trait>>` / `Pin<&mut T>` as `Pin<&mut dyn Trait>`.
        if self.sema.pin_inner_ty(hi.ty).is_some() && self.sema.pin_inner_ty(target).is_some() {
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
        self.primitive_cast(hi, target, span)
    }

    /// Converts between primitive types, pointers, and enums without fields. `f16` is a
    /// library type, converted through `f64`.
    fn primitive_cast(
        &mut self,
        value: HirExpr,
        target: TypeId,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let half = self.sema.core_f16_ty();
        if half == Some(value.ty) {
            let wide = self.convert_half("__to_f64", value, span)?;
            return self.primitive_cast(wide, target, span);
        }
        if half == Some(target) && self.sema.types.is_numeric(value.ty) {
            let wide = self.primitive_cast(value, TY_F64, span)?;
            return self.convert_half("__from_f64", wide, span);
        }
        if value.ty != target && !self.sema.types.is_primitive_cast(value.ty, target) {
            let types = &self.sema.types;
            let (from, to) = (types.type_name(value.ty), types.type_name(target));
            let message = format!("non-primitive cast: `{from}` as `{to}`");
            return Err(RustError::new(Phase::Sema, span, message));
        }
        Ok(HirExpr {
            kind: HirExprKind::Cast {
                expr: Box::new(value),
            },
            ty: target,
            span,
        })
    }

    fn convert_half(
        &mut self,
        function: &str,
        value: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let half = self.sema.core_f16_ty();
        let callee = half.and_then(|ty| self.sema.get_inherent_method(ty, function));
        let callee = callee
            .ok_or_else(|| RustError::new(Phase::Sema, span, "`f16` needs the core library"))?;
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee,
                args: vec![value],
            },
            ty: self.sema.fn_sigs[callee.0 as usize].ret,
            span,
        })
    }
}

fn expr_needs_raw_ptr_hint(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::MethodCall(__mc)
            if let MethodCallExpr {
                method,
                ty_args,
                args,
                ..
            } = __mc.as_ref()
                && ty_args.is_empty() =>
        {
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
            ExprKind::QualifiedPath(__qe)
                if { let QualifiedPathExpr { item, ty_args, .. } = __qe.as_ref(); ty_args.is_empty() && item == "cast" }),
        ExprKind::Cast { ty, .. } => type_expr_has_infer(ty),
        ExprKind::Block { block, .. } => block.tail.as_deref().is_some_and(expr_needs_raw_ptr_hint),
        _ => false,
    }
}
