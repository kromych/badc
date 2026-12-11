//! Method resolution, receiver auto-deref, and `dyn Trait` vtable dispatch.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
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

use super::BodyChecker;
use super::ast_util::{
    expr_needs_inference_hint, is_bare_none_path, is_untyped_int_expr, is_untyped_num_lit,
};

impl<'a> BodyChecker<'a> {
    pub(super) fn coerce_self_receiver(
        &mut self,
        mut hrecv: HirExpr,
        recv_span: Span,
        base_ty: TypeId,
        want_ref: bool,
        want_mut: bool,
        target_ref: TypeId,
    ) -> Result<HirExpr, RustError> {
        // Peel extra layers of references (`&&T` -> `&T` or `T`) until we reach `target_ref` or `base_ty`.
        loop {
            let rty = hrecv.ty;
            if rty == target_ref {
                return Ok(hrecv);
            }
            if want_ref
                && matches!(self.sema.types.get(rty), TypeKind::Ref { inner, .. } if *inner == base_ty)
            {
                return self.coerce_expr(hrecv, target_ref);
            }
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(rty).clone()
                && !self.sema.types.is_unsized(inner)
                && rty != base_ty
            {
                hrecv = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hrecv),
                    },
                    ty: inner,
                    span: recv_span,
                };
                continue;
            }
            break;
        }
        let rty = hrecv.ty;
        if want_ref {
            if rty == target_ref {
                Ok(hrecv)
            } else if matches!(self.sema.types.get(rty), TypeKind::Ref { inner, .. } if *inner == base_ty)
            {
                self.coerce_expr(hrecv, target_ref)
            } else {
                Ok(HirExpr {
                    kind: HirExprKind::Unary {
                        op: if want_mut {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(hrecv),
                    },
                    ty: target_ref,
                    span: recv_span,
                })
            }
        } else {
            self.coerce_expr(hrecv, target_ref)
        }
    }

    pub(super) fn check_method_call(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // 0. Built-in `(lo..hi).contains(&x)` / `(lo..=hi).contains(&x)` on range expressions.
        if method == "contains"
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &receiver.kind
        {
            return self.check_range_contains(
                start.as_deref(),
                end.as_deref(),
                *inclusive,
                &args[0],
                span,
            );
        }

        // 0b. Calling a `&mut [T]` method on `base[a..b]` (e.g. `v[i..].rotate_left(1)`).
        if matches!(
            method,
            "iter_mut"
                | "reverse"
                | "swap"
                | "copy_from_slice"
                | "fill"
                | "sort"
                | "sort_by"
                | "sort_unstable"
                | "sort_unstable_by"
                | "rotate_left"
                | "rotate_right"
                | "get_mut"
                | "get_unchecked_mut"
                | "first_mut"
                | "last_mut"
                | "split_at_mut"
        ) && let ExprKind::Index { base, index } = &receiver.kind
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &index.kind
        {
            let hrecv = self.check_slice_expr(
                base,
                start.as_deref(),
                end.as_deref(),
                *inclusive,
                true,
                receiver.span,
            )?;
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                ty_args,
                args,
                expected,
                span,
                0,
            );
        }

        let mut recv_exp = if is_untyped_num_lit(receiver) {
            if matches!(
                method,
                "min"
                    | "max"
                    | "wrapping_add"
                    | "wrapping_sub"
                    | "wrapping_mul"
                    | "saturating_add"
                    | "saturating_sub"
                    | "checked_add"
                    | "checked_sub"
            ) {
                expected
                    .filter(|&t| self.sema.types.is_numeric(t))
                    .or_else(|| args.first().and_then(|a| self.quick_infer_expr_ty(a)))
            } else {
                expected.filter(|&t| self.sema.types.is_numeric(t))
            }
        } else {
            None
        };
        if recv_exp.is_none()
            && matches!(
                method,
                "filter" | "map" | "for_each" | "any" | "all" | "find" | "flat_map" | "filter_map"
            )
            && args.len() == 1
            && let ExprKind::Range {
                start: Some(lo),
                end: Some(hi),
                inclusive,
            } = &receiver.kind
            && is_untyped_int_expr(lo)
            && is_untyped_int_expr(hi)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
        {
            let cname = match &cparams[0].pat.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => Some(name.as_str()),
                PatKind::Ref { inner, .. } => match &inner.kind {
                    PatKind::Ident {
                        name, subpat: None, ..
                    } => Some(name.as_str()),
                    _ => None,
                },
                _ => None,
            };
            if let Some(cname) = cname
                && let Some(ht) = self
                    .scan_expr_for_var_hint(cname, cbody)
                    .filter(|&t| self.sema.types.is_int(t))
                && let Some(cm) = self.sema.core_mod_id
                && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(if *inclusive {
                    "RangeInclusive"
                } else {
                    "Range"
                })
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(ht)],
                    receiver.span,
                )
            {
                recv_exp = Some(rty);
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Call { callee, .. } = &receiver.kind
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ..
            } = &callee.kind
            && segs.len() >= 2
            && parent_ty_args.is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            let recv_gid = self.unwrap_generic_type_alias(raw_gid);
            let n_impls = self.sema.trait_impls.len();
            for imp_idx in 0..n_impls {
                if self.sema.trait_impls[imp_idx].trait_id != Some(from_tid) {
                    continue;
                }
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let imp_generics = self.sema.trait_impls[imp_idx].block.generics.clone();
                let imp_target = self.sema.trait_impls[imp_idx].block.target.clone();
                let first_targ = self.sema.trait_impls[imp_idx]
                    .block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                    .cloned();
                let Some(GenericArg::Type(from_te)) = first_targ else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&imp_generics, &imp_target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(&from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && self
                            .sema
                            .mono_type_origin
                            .get(&from_ty)
                            .is_some_and(|(og, _)| *og == recv_gid)
                    {
                        recv_exp = Some(from_ty);
                        break;
                    }
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "or" | "or_else" | "xor" | "filter" | "inspect")
            && (is_bare_none_path(receiver) || expr_needs_inference_hint(receiver))
        {
            recv_exp = expected.or_else(|| {
                if matches!(method, "or" | "xor") {
                    args.first().and_then(|a| self.quick_infer_expr_ty(a))
                } else {
                    None
                }
            });
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "unwrap" | "expect" | "ok" | "unwrap_or" | "unwrap_or_default"
            )
            && let Some(exp_ty) = expected
            && (self.expr_has_unbound_generic_ret(receiver)
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: inner_m, .. }
                        if matches!(inner_m.as_str(), "try_into" | "parse")
                ))
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let ok_ty_opt = if method == "ok" {
                match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
            } else {
                Some(exp_ty)
            };
            if let Some(ok_ty) = ok_ty_opt {
                let err_ty = self
                    .sema
                    .resolve_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("array"),
                            String::from("TryFromSliceError"),
                        ],
                        self.mod_id,
                        None,
                    )
                    .unwrap_or(TY_UNIT);
                if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                    span,
                ) {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && self.expr_has_unbound_generic_ret(receiver)
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: a_ty_args,
            } = &args[0].kind
            && parent_ty_args.is_empty()
            && a_ty_args.is_empty()
        {
            let param0_ty = if let Some((enum_ty, v_idx)) =
                self.sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty)
                && et.variants[v_idx].fields.len() == 1
            {
                Some(et.variants[v_idx].fields[0].ty)
            } else if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Struct(st) = self.sema.types.get(st_ty)
                && st.is_tuple
                && st.fields.len() == 1
            {
                Some(st.fields[0].ty)
            } else if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                && self.sema.fn_sigs[fid.0 as usize].params.len() == 1
            {
                Some(self.sema.fn_sigs[fid.0 as usize].params[0])
            } else {
                let ctx_ty = expected.unwrap_or(self.ret_ty);
                let inner_ok = match self.sema.types.get(ctx_ty).clone() {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                };
                if let Some(ok_ty) = inner_ok {
                    if segs.last().map(String::as_str) == Some("Some")
                        && let Some((gid, margs)) = self.sema.mono_type_origin.get(&ok_ty).cloned()
                        && self.sema.generic_types[gid.0 as usize].name == "Option"
                        && let Some(MonoArg::Type(t)) = margs.first()
                    {
                        Some(*t)
                    } else if segs.len() >= 2 && segs.last().map(String::as_str) == Some("new") {
                        self.sema
                            .box_inner_ty(ok_ty)
                            .or_else(|| self.sema.rc_inner_ty(ok_ty))
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(p0) = param0_ty {
                let ctx_ty = expected.unwrap_or(self.ret_ty);
                if let TypeKind::Enum(et) = self.sema.types.get(ctx_ty).clone() {
                    if let Some(ev) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && let Some(res_gid) = self.sema.core_result_gid()
                    {
                        recv_exp = self
                            .sema
                            .instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(p0), MonoArg::Type(ev.fields[0].ty)],
                                span,
                            )
                            .ok();
                    } else if et
                        .variants
                        .iter()
                        .any(|v| v.name == "Some" && v.fields.len() == 1)
                        && let Some(opt_gid) = self.sema.core_option_gid()
                    {
                        recv_exp = self
                            .sema
                            .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(p0)], span)
                            .ok();
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map_err"
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && (self.expr_has_unbound_generic_ret(receiver)
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: inner_m, .. }
                        if matches!(inner_m.as_str(), "try_into" | "parse")
                ))
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(TY_UNIT)],
                span,
            )
        {
            recv_exp = Some(rt);
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let ExprKind::Call { callee, .. } = &receiver.kind
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: ctor_ty_args,
            } = &callee.kind
            && segs.len() >= 2
            && parent_ty_args.is_empty()
            && ctor_ty_args.is_empty()
            && let Some(recv_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            // Infer receiver type for builder chains like `RcVecBuilder::new().build()`
            // by unifying `method`'s return type on `impl<...> Recv<...>` against `expected`.
            let n_imp = self.sema.generic_impls.len();
            for idx in 0..n_imp {
                let imp_mod = self.sema.generic_impls[idx].mod_id;
                let imp_target = self.sema.generic_impls[idx].block.target.clone();
                let target_matches = match &imp_target.kind {
                    TypeExprKind::Path { segs: tsegs, .. } => {
                        self.sema.resolve_generic_type_path(tsegs, imp_mod) == Some(recv_gid)
                    }
                    _ => false,
                };
                if !target_matches {
                    continue;
                }
                let ret_opt = self.sema.generic_impls[idx]
                    .block
                    .items
                    .iter()
                    .find_map(|it| {
                        if let ItemKind::Fn(f) = &it.kind
                            && f.name == method
                            && f.generics.is_empty()
                        {
                            f.ret.clone()
                        } else {
                            None
                        }
                    });
                let Some(ret_te) = ret_opt else {
                    continue;
                };
                let imp_generics = self.sema.generic_impls[idx].block.generics.clone();
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_te,
                    exp_ty,
                    &imp_generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                if let Some(resolved_recv) =
                    self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                {
                    recv_exp = Some(resolved_recv);
                    break;
                }
            }
        }
        if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Range {
                start: Some(_),
                end: Some(_),
                inclusive,
            } = &receiver.kind
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops")
        {
            let elem_ty = self
                .sema
                .core_trait_id("iter", "IntoIterator")
                .and_then(|iitid| self.sema.resolve_assoc_type(exp_ty, Some(iitid), "Item"))
                .or_else(|| {
                    self.sema
                        .mono_type_origin
                        .get(&exp_ty)
                        .and_then(|(_, margs)| {
                            margs.first().and_then(|ma| match ma {
                                MonoArg::Type(t) => Some(*t),
                                _ => None,
                            })
                        })
                });
            let rname = if *inclusive {
                "RangeInclusive"
            } else {
                "Range"
            };
            if let Some(et) = elem_ty
                && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
                && let Ok(rty) =
                    self.sema
                        .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(et)], span)
            {
                recv_exp = Some(rty);
            }
        }
        if recv_exp.is_none()
            && method == "as_ptr"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ptr { inner, .. } = self.sema.types.get(exp_ty).clone()
            && !self.sema.types.is_unsized(inner)
            && matches!(receiver.kind, ExprKind::MethodCall { .. })
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ptr_mod) = self.sema.modules[cm].submodules.get("ptr")
            && let Some(&nn_gid) = self.sema.modules[ptr_mod].generic_types.get("NonNull")
            && let Ok(nn_ty) =
                self.sema
                    .instantiate_generic_type_mono(nn_gid, vec![MonoArg::Type(inner)], span)
        {
            recv_exp = Some(nn_ty);
        }
        if recv_exp.is_none() && is_untyped_int_expr(receiver) {
            recv_exp = self.infer_int_ty_for_method(method);
        }
        let eff_expected = if expected.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: pty_args,
            } = &receiver.kind
            && segs.len() == 1
            && parent_ty_args.is_empty()
            && pty_args.is_empty()
        {
            self.param_into_hints.get(&segs[0]).copied()
        } else {
            expected
        };
        let hrecv = self.check_expr(receiver, recv_exp)?;
        self.check_method_call_on_hir(
            hrecv,
            receiver.span,
            method,
            ty_args,
            args,
            eff_expected,
            span,
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_method_call_on_hir(
        &mut self,
        hrecv: HirExpr,
        recv_span: Span,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
        deref_depth: usize,
    ) -> Result<HirExpr, RustError> {
        let rty = hrecv.ty;

        // 1. Built-in methods on slices, `&str`, fixed arrays, and raw pointers.
        // Peel multi-level references (e.g. `&&str`, `&&[T]`) down to a single ref.
        let mut slice_recv = hrecv.clone();
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(slice_recv.ty).clone()
            && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
        {
            slice_recv = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(slice_recv),
                },
                ty: inner,
                span: recv_span,
            };
        }
        if (ty_args.is_empty()
            || matches!(
                method,
                "parse"
                    | "cast"
                    | "first_chunk"
                    | "last_chunk"
                    | "binary_search_by"
                    | "binary_search_by_key"
                    | "try_into"
            ))
            && let Some(res) = self.try_builtin_slice_or_array_method(
                slice_recv, method, ty_args, args, expected, span,
            )?
        {
            return Ok(res);
        }

        // 2. Built-in methods on integers and floats.
        let stripped_recv = self.auto_deref_all(hrecv.clone());
        if ty_args.is_empty()
            && let Some(res) =
                self.try_builtin_primitive_method(&stripped_recv, method, args, expected, span)?
        {
            return Ok(res);
        }

        // 3. Probe inherent, generic impl, and trait impl methods one auto-deref step at a time
        // so e.g. `impl Trait for &&&Foo` takes precedence over `impl Foo` on `&&&Foo`.
        let mut deref_candidates = vec![rty];
        let mut cur_ty = rty;
        while let TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } =
            self.sema.types.get(cur_ty).clone()
        {
            if self.sema.types.is_unsized(inner) {
                break;
            }
            deref_candidates.push(inner);
            cur_ty = inner;
        }

        for &target_self in &deref_candidates {
            // Check inherent methods on `target_self`, and also `&self`/`&mut self` inherent
            // methods on `*target_self` (exact receiver match without extra auto-ref/auto-deref).
            let mut inh_targets = vec![(target_self, false)];
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(target_self).clone()
                && !matches!(self.sema.types.get(inner), TypeKind::DynTrait(_))
            {
                inh_targets.push((inner, true));
            }
            for &(inh_self, require_ref_self) in &inh_targets {
                if ty_args.is_empty()
                    && let Some(&fid) = self
                        .sema
                        .inherent_methods
                        .get(&(inh_self, String::from(method)))
                    && self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                {
                    let want_ref_ok = !require_ref_self
                        || self.sema.fn_sigs[fid.0 as usize]
                            .self_param
                            .is_some_and(|(wr, _)| wr);
                    if want_ref_ok {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        if !self.sema.subst_stack.is_empty()
                            && let Some(exp) = expected
                            && sig.ret != exp
                            && sig.ret != TY_NEVER
                            && let Some((_, impl_subst, fdecl, _, fn_mod, _)) =
                                self.sema.find_trait_impl_method(inh_self, method, None)
                        {
                            self.sema.push_subst(impl_subst);
                            let tret = match &fdecl.ret {
                                Some(rt) => self.sema.resolve_type(rt, fn_mod, Some(inh_self)).ok(),
                                None => Some(TY_UNIT),
                            };
                            self.sema.pop_subst();
                            if tret == Some(exp) {
                                continue;
                            }
                        }
                        let (want_ref, want_mut) = sig.self_param.unwrap();
                        if args.len() + 1 != sig.params.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "method `{method}` expects {} arguments, found {}",
                                    sig.params.len() - 1,
                                    args.len()
                                ),
                            ));
                        }
                        let self_arg = self.coerce_self_receiver(
                            hrecv,
                            recv_span,
                            inh_self,
                            want_ref,
                            want_mut,
                            sig.params[0],
                        )?;
                        let mut hargs = Vec::with_capacity(args.len() + 1);
                        hargs.push(self_arg);
                        for (a, &pt) in args.iter().zip(sig.params[1..].iter()) {
                            let ha = self.check_expr(a, Some(pt))?;
                            hargs.push(self.coerce_expr(ha, pt)?);
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: hargs,
                            },
                            ty: sig.ret,
                            span,
                        });
                    }
                }

                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(inh_self, method)
                    && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                {
                    let want_ref_ok = !require_ref_self
                        || fdecl
                            .params
                            .first()
                            .is_some_and(|p| matches!(p, FnParam::SelfParam { is_ref: true, .. }));
                    if want_ref_ok {
                        let impl_generics =
                            self.sema.generic_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: String::from(method),
                            },
                            imp_mod,
                            imp_file,
                            Some(inh_self),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            Some((hrecv, recv_span)),
                            args,
                            expected,
                            span,
                        );
                    }
                }
            }

            // Dynamic method dispatch on `&dyn Trait` / `&mut dyn Trait` (and inherent
            // `impl dyn Trait`) BEFORE general trait-impl search on `&mut dyn Trait`, so
            // `self.deref_mut().method()` dispatches through the vtable instead of re-entering
            // blanket `impl<R: DerefMut> Trait for R` infinitely.
            if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(hrecv.clone()) {
                if let Some(&fid) = self
                    .sema
                    .inherent_methods
                    .get(&(dyn_ty, String::from(method)))
                {
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    if sig.params.len() == args.len() + 1 {
                        let self_arg = self.coerce_expr(dyn_recv, sig.params[0])?;
                        let mut hargs = Vec::with_capacity(args.len() + 1);
                        hargs.push(self_arg);
                        for (a, &pt) in args.iter().zip(sig.params[1..].iter()) {
                            let ha = self.check_expr(a, Some(pt))?;
                            hargs.push(self.coerce_expr(ha, pt)?);
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: hargs,
                            },
                            ty: sig.ret,
                            span,
                        });
                    }
                }
                if let Some(res) =
                    self.try_emit_dyn_method_call(dyn_recv, dyn_ty, method, args, span)?
                {
                    return Ok(res);
                }
            }

            let mut trait_probes: Vec<(TypeId, Option<bool>)> = vec![(target_self, Some(false))];
            if let TypeKind::Ref {
                mutable: recv_mut,
                inner,
            } = self.sema.types.get(target_self).clone()
            {
                if recv_mut {
                    let imm_ref = self.sema.types.intern_ref(false, inner);
                    trait_probes.push((imm_ref, Some(false)));
                }
                if !matches!(self.sema.types.get(inner), TypeKind::DynTrait(_)) {
                    trait_probes.push((inner, Some(true)));
                }
            }
            trait_probes.push((target_self, Some(true)));
            for (tr_self, want_ref_opt) in trait_probes {
                let mut found_tr = None;
                if method == "extend"
                    && args.len() == 1
                    && let Some(ext_tid) = self.sema.core_trait_id("iter", "Extend")
                {
                    let arg_ty_opt = self
                        .quick_infer_expr_ty(&args[0])
                        .or_else(|| self.check_expr(&args[0], None).ok().map(|h| h.ty));
                    if let Some(arg_ty) = arg_ty_opt
                        && let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(item_ty) =
                            self.sema.resolve_assoc_type(arg_ty, Some(ii_tid), "Item")
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ext_tid),
                            &[item_ty],
                            true,
                        );
                    }
                }
                if found_tr.is_none()
                    && args.len() == 1
                    && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                {
                    found_tr = self.find_ref_aware_trait_method(tr_self, method, aty, true);
                }
                if found_tr.is_none()
                    && let Some(exp_ty) = expected
                {
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[exp_ty], true);
                    if found_tr.is_none()
                        && let Some(inner) = self.sema.types.deref_inner(exp_ty)
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[inner],
                            true,
                        );
                    }
                }
                if found_tr.is_none() {
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[], true);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_tr
                    && let Some(FnParam::SelfParam {
                        is_ref,
                        is_mut: want_mut,
                        ..
                    }) = fdecl.params.first()
                {
                    if let Some(wr) = want_ref_opt
                        && *is_ref != wr
                    {
                        continue;
                    }
                    if tr_self != target_self
                        && *want_mut
                        && matches!(
                            self.sema.types.get(target_self),
                            TypeKind::Ref { mutable: false, .. }
                        )
                    {
                        continue;
                    }
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        fn_mod,
                        fn_file,
                        Some(tr_self),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((hrecv, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
            }
        }

        // 5a. Built-in `.into()` via `From<Self>` before `Deref` auto-forwarding so
        // container conversions like `OsString::into() -> PathBuf` match the outer type first.
        if method == "into" && args.is_empty() && ty_args.is_empty() {
            let mut stripped_for_into = hrecv.clone();
            while let TypeKind::Ref { inner, .. } =
                self.sema.types.get(stripped_for_into.ty).clone()
            {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                stripped_for_into = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(stripped_for_into),
                    },
                    ty: inner,
                    span: recv_span,
                };
            }
            if let Some(res) =
                self.try_emit_into_expr(&hrecv, &stripped_for_into, expected, span)?
            {
                return Ok(res);
            }
        }
        // 5a2. Built-in `.try_into()` via `TryFrom<Self>::try_from` (e.g. `usize::try_into()`).
        if method == "try_into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
        {
            let target_ok = ok_v.fields[0].ty;
            let mut stripped_for_ti = hrecv.clone();
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(stripped_for_ti.ty).clone()
            {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                stripped_for_ti = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(stripped_for_ti),
                    },
                    ty: inner,
                    span: recv_span,
                };
            }
            if let Some(tf_tid) = self.sema.core_trait_id("convert", "TryFrom")
                && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                    .sema
                    .find_trait_impl_method_with_trait_args(
                        target_ok,
                        "try_from",
                        Some(tf_tid),
                        &[hrecv.ty],
                    )
                    .or_else(|| {
                        self.sema.find_trait_impl_method_with_trait_args(
                            target_ok,
                            "try_from",
                            Some(tf_tid),
                            &[stripped_for_ti.ty],
                        )
                    })
                && fdecl.params.len() == 1
                && let Ok(fid) = self.instantiate_trait_method_direct(
                    impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, target_ok, "try_from",
                    span,
                )
            {
                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                let arg_val = if sig.params[0] == hrecv.ty {
                    hrecv.clone()
                } else {
                    self.coerce_expr(stripped_for_ti, sig.params[0])?
                };
                return Ok(HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: fid,
                        args: vec![arg_val],
                    },
                    ty: sig.ret,
                    span,
                });
            }
        }

        // 5b. Smart-pointer / container Deref auto-forwarding (`Box<T>`, `Rc<T>`, `Arc<T>`, `Vec<T>`, `String`).
        if deref_depth < 4 {
            let mut base_recv = hrecv.clone();
            let mut is_mut_ref = true;
            while let TypeKind::Ref { mutable, inner } = self.sema.types.get(base_recv.ty).clone() {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                is_mut_ref = mutable;
                base_recv = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(base_recv),
                    },
                    ty: inner,
                    span: recv_span,
                };
            }
            if let Some(box_in) = self.sema.box_inner_ty(base_recv.ty) {
                let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base_recv),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: ptr_ty,
                    span: recv_span,
                };
                let derefed = if self.sema.types.is_unsized(box_in) {
                    let rref_ty = self.sema.types.intern_ref(is_mut_ref, box_in);
                    HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(ptr_expr),
                        },
                        ty: rref_ty,
                        span: recv_span,
                    }
                } else {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(ptr_expr),
                        },
                        ty: box_in,
                        span: recv_span,
                    }
                };
                return self.check_method_call_on_hir(
                    derefed,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if let Some(rc_in) = self.sema.rc_inner_ty(base_recv.ty)
                && let TypeKind::Struct(st) = self.sema.types.get(base_recv.ty).clone()
                && let Some(rc_ptr_f) = st.fields.first()
                && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                && ib.fields.len() >= 2
            {
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base_recv),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: rc_ptr_f.ty,
                    span: recv_span,
                };
                let deref_box = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(ptr_expr),
                    },
                    ty: inner_box_ty,
                    span: recv_span,
                };
                let val_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(deref_box),
                        field_idx: 1,
                        offset: ib.fields[1].offset,
                        is_packed: false,
                    },
                    ty: rc_in,
                    span: recv_span,
                };
                return self.check_method_call_on_hir(
                    val_expr,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if let Some(elem) = self.sema.vec_elem_ty(base_recv.ty) {
                let sl = self.make_vec_slice_expr(base_recv, elem, is_mut_ref, recv_span);
                return self.check_method_call_on_hir(
                    sl,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if self.sema.is_string_ty(base_recv.ty) {
                let sref = self.make_string_str_expr(base_recv, recv_span);
                return self.check_method_call_on_hir(
                    sref,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
            if let Some((dref_call, target_ty)) =
                self.try_call_deref_trait(base_recv, is_mut_ref, recv_span)?
            {
                let derefed = if self.sema.types.is_unsized(target_ty) {
                    dref_call
                } else {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(dref_call),
                        },
                        ty: target_ty,
                        span: recv_span,
                    }
                };
                return self.check_method_call_on_hir(
                    derefed,
                    recv_span,
                    method,
                    ty_args,
                    args,
                    expected,
                    span,
                    deref_depth + 1,
                );
            }
        }

        // 5c. Built-in `.to_string()`, `.to_owned()`, `.to_vec()`, `.into()`.
        if method == "to_string"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.emit_to_string_expr(stripped_recv.clone(), span)?
        {
            return Ok(res);
        }
        if method == "to_owned" && args.is_empty() && ty_args.is_empty() {
            if self.sema.types.is_str_ref(stripped_recv.ty)
                && let Some(res) = self.emit_to_string_expr(stripped_recv.clone(), span)?
            {
                return Ok(res);
            }
            if let Some(res) = self.try_emit_slice_to_vec(hrecv.clone(), span)? {
                return Ok(res);
            }
            return self.check_method_call_on_hir(
                hrecv,
                recv_span,
                "clone",
                ty_args,
                args,
                expected,
                span,
                deref_depth + 1,
            );
        }
        if method == "to_vec"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.try_emit_slice_to_vec(hrecv.clone(), span)?
        {
            return Ok(res);
        }
        if method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.try_emit_into_expr(&hrecv, &stripped_recv, expected, span)?
        {
            return Ok(res);
        }

        // 6. Built-in `.clone()` fallback for Copy / `#[derive(Clone)]` value types.
        if method == "clone" && args.is_empty() && ty_args.is_empty() {
            if !self.sema.type_needs_drop(stripped_recv.ty) {
                return Ok(stripped_recv);
            }
            return self.emit_structural_clone(hrecv, stripped_recv, span);
        }

        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "no method named `{method}` found for type `{}`",
                self.sema.types.type_name(rty)
            ),
        ))
    }

    pub(super) fn peel_to_dyn_ref(&mut self, mut expr: HirExpr) -> Option<(HirExpr, TypeId)> {
        loop {
            if let Some(inner) = self.sema.box_inner_ty(expr.ty) {
                let leaf = self.sema.types.peel_single_field_wrappers(inner);
                if matches!(self.sema.types.get(leaf), TypeKind::DynTrait(_)) {
                    let span = expr.span;
                    let fptr_ty = self.sema.types.intern_ptr(true, inner);
                    let fat = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(expr),
                            field_idx: 0,
                            offset: 0,
                            is_packed: false,
                        },
                        ty: fptr_ty,
                        span,
                    };
                    if leaf == inner {
                        return Some((fat, inner));
                    }
                    let leaf_ptr_ty = self.sema.types.intern_ptr(true, leaf);
                    return Some((
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(fat),
                            },
                            ty: leaf_ptr_ty,
                            span,
                        },
                        leaf,
                    ));
                }
            }
            match self.sema.types.get(expr.ty).clone() {
                TypeKind::Ref { mutable, inner } => {
                    let leaf = self.sema.types.peel_single_field_wrappers(inner);
                    if matches!(self.sema.types.get(leaf), TypeKind::DynTrait(_)) {
                        if leaf == inner {
                            return Some((expr, inner));
                        }
                        let span = expr.span;
                        let leaf_ref_ty = self.sema.types.intern_ref(mutable, leaf);
                        return Some((
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(expr),
                                },
                                ty: leaf_ref_ty,
                                span,
                            },
                            leaf,
                        ));
                    }
                    if matches!(
                        self.sema.types.get(inner),
                        TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                    ) || self.sema.box_inner_ty(inner).is_some()
                    {
                        let span = expr.span;
                        expr = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(expr),
                            },
                            ty: inner,
                            span,
                        };
                        continue;
                    }
                    return None;
                }
                TypeKind::Ptr { mutable, inner } => {
                    let leaf = self.sema.types.peel_single_field_wrappers(inner);
                    if matches!(self.sema.types.get(leaf), TypeKind::DynTrait(_)) {
                        if leaf == inner {
                            return Some((expr, inner));
                        }
                        let span = expr.span;
                        let leaf_ptr_ty = self.sema.types.intern_ptr(mutable, leaf);
                        return Some((
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(expr),
                                },
                                ty: leaf_ptr_ty,
                                span,
                            },
                            leaf,
                        ));
                    }
                    if matches!(
                        self.sema.types.get(inner),
                        TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                    ) || self.sema.box_inner_ty(inner).is_some()
                    {
                        let span = expr.span;
                        expr = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(expr),
                            },
                            ty: inner,
                            span,
                        };
                        continue;
                    }
                    return None;
                }
                TypeKind::DynTrait(_) => {
                    if let HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } = expr.kind
                    {
                        expr = *inner;
                        continue;
                    }
                    let span = expr.span;
                    let dyn_ty = expr.ty;
                    let ref_ty = self.sema.types.intern_ref(false, dyn_ty);
                    return Some((
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(expr),
                            },
                            ty: ref_ty,
                            span,
                        },
                        dyn_ty,
                    ));
                }
                _ => return None,
            }
        }
    }

    pub(super) fn try_emit_dyn_method_call(
        &mut self,
        dyn_recv: HirExpr,
        dyn_ty: TypeId,
        method: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let TypeKind::DynTrait(dt) = self.sema.types.get(dyn_ty).clone() else {
            return Ok(None);
        };
        let slots = self.sema.dyn_vtable_slots(dyn_ty);
        let Some((slot_idx, (_, _, decl_opt))) = slots
            .into_iter()
            .enumerate()
            .find(|(_, (_, mname, _))| mname == method)
        else {
            return Ok(None);
        };
        let Some((fdecl, trait_mod)) = decl_opt else {
            return Ok(None);
        };
        let subst = self.sema.dyn_trait_subst(&dt);
        self.sema.push_subst(subst);
        let mut param_tys = Vec::new();
        let mut resolve_err: Option<RustError> = None;
        for p in fdecl.params.iter().skip(1) {
            if let FnParam::Typed { ty, .. } = p {
                match self.sema.resolve_type(ty, trait_mod, Some(dyn_ty)) {
                    Ok(pt) => param_tys.push(pt),
                    Err(e) => {
                        resolve_err = Some(e);
                        break;
                    }
                }
            }
        }
        let ret_ty = if resolve_err.is_none() {
            match &fdecl.ret {
                Some(rt) => match self.sema.resolve_type(rt, trait_mod, Some(dyn_ty)) {
                    Ok(t) => t,
                    Err(e) => {
                        resolve_err = Some(e);
                        TY_UNIT
                    }
                },
                None => TY_UNIT,
            }
        } else {
            TY_UNIT
        };
        self.sema.pop_subst();
        if let Some(e) = resolve_err {
            return Err(e);
        }
        if args.len() != param_tys.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "method `{method}` expects {} arguments, found {}",
                    param_tys.len(),
                    args.len()
                ),
            ));
        }
        let mut hargs = Vec::with_capacity(args.len());
        for (a, &pt) in args.iter().zip(param_tys.iter()) {
            let ha = self.check_expr(a, Some(pt))?;
            hargs.push(self.coerce_expr(ha, pt)?);
        }
        Ok(Some(HirExpr {
            kind: HirExprKind::DynMethodCall {
                receiver: Box::new(dyn_recv),
                slot: slot_idx,
                args: hargs,
                param_tys,
                ret_ty,
            },
            ty: ret_ty,
            span,
        }))
    }

    pub(super) fn can_upcast_dyn_prefix(&self, sub_dyn: TypeId, super_dyn: TypeId) -> bool {
        let sub_slots = self.sema.dyn_vtable_slots(sub_dyn);
        let super_slots = self.sema.dyn_vtable_slots(super_dyn);
        if super_slots.len() > sub_slots.len() {
            return false;
        }
        super_slots
            .iter()
            .zip(sub_slots.iter())
            .all(|((ta, na, _), (tb, nb, _))| ta == tb && na == nb)
    }

    fn infer_int_ty_for_method(&mut self, method: &str) -> Option<TypeId> {
        if matches!(
            method,
            "clone"
                | "cmp"
                | "partial_cmp"
                | "eq"
                | "ne"
                | "min"
                | "max"
                | "clamp"
                | "abs"
                | "unsigned_abs"
                | "signum"
                | "pow"
                | "count_ones"
                | "count_zeros"
                | "leading_zeros"
                | "trailing_zeros"
                | "leading_ones"
                | "trailing_ones"
                | "rotate_left"
                | "rotate_right"
                | "swap_bytes"
                | "reverse_bits"
                | "to_le"
                | "to_be"
                | "from_le"
                | "from_be"
                | "to_le_bytes"
                | "to_be_bytes"
                | "to_ne_bytes"
                | "is_power_of_two"
                | "next_power_of_two"
                | "checked_add"
                | "checked_sub"
                | "checked_mul"
                | "checked_div"
                | "checked_rem"
                | "checked_neg"
                | "checked_shl"
                | "checked_shr"
                | "wrapping_add"
                | "wrapping_sub"
                | "wrapping_mul"
                | "wrapping_div"
                | "wrapping_rem"
                | "wrapping_neg"
                | "wrapping_shl"
                | "wrapping_shr"
                | "saturating_add"
                | "saturating_sub"
                | "saturating_mul"
                | "overflowing_add"
                | "overflowing_sub"
                | "overflowing_mul"
                | "div_euclid"
                | "rem_euclid"
                | "ilog2"
                | "ilog10"
                | "to_string"
        ) {
            return None;
        }
        let has_method = |this: &mut Self, t: TypeId| -> bool {
            this.sema
                .inherent_methods
                .contains_key(&(t, String::from(method)))
                || this.sema.find_trait_impl_method(t, method, None).is_some()
        };
        if has_method(self, TY_I32) {
            return None;
        }
        let cands = [
            TY_ISIZE, TY_USIZE, TY_I64, TY_U64, TY_U32, TY_I16, TY_U16, TY_I8, TY_U8, TY_I128,
            TY_U128,
        ];
        let mut found: Option<TypeId> = None;
        for &t in &cands {
            if has_method(self, t) {
                if found.is_some() {
                    return None;
                }
                found = Some(t);
            }
        }
        found
    }

    pub(super) fn infer_untyped_int_from_trait_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
    ) -> Option<TypeId> {
        let (is_ref, is_mut, inner_arg, inner_pte) = match (&arg.kind, &pte.kind) {
            (
                ExprKind::Unary {
                    op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                    expr: ia,
                },
                TypeExprKind::Ref { mutable, inner: ip },
            ) => (
                true,
                *mutable || *op == UnaryOp::AddrOfMut,
                ia.as_ref(),
                ip.as_ref(),
            ),
            _ => (false, false, arg, pte),
        };
        if !is_untyped_int_expr(inner_arg) {
            return None;
        }
        let TypeExprKind::Path { segs, args } = &inner_pte.kind else {
            return None;
        };
        if segs.len() != 1 || !args.is_empty() {
            return None;
        }
        let pname = &segs[0];
        let bounds = generics.iter().find_map(|g| match g {
            GenericParam::Type {
                name, trait_bounds, ..
            } if name == pname && !trait_bounds.is_empty() => Some(trait_bounds.clone()),
            _ => None,
        })?;
        let mut req_tids = Vec::new();
        for bp in &bounds {
            if let Some(last) = bp.last()
                && matches!(
                    last.as_str(),
                    "Sized" | "Copy" | "Clone" | "Send" | "Sync" | "Unpin" | "Eq" | "PartialEq"
                )
            {
                continue;
            }
            if let Some(tid) = self.sema.resolve_trait_path(bp, tpl_mod) {
                req_tids.push(tid);
            }
        }
        if req_tids.is_empty() {
            return None;
        }
        let sat_all = |this: &mut Self, t: TypeId| -> bool {
            req_tids
                .iter()
                .all(|&tid| this.sema.type_implements_trait(t, tid))
        };
        if sat_all(self, TY_I32) {
            return None;
        }
        let cands = [
            TY_ISIZE, TY_USIZE, TY_I64, TY_U64, TY_U32, TY_I16, TY_U16, TY_I8, TY_U8, TY_I128,
            TY_U128,
        ];
        let mut found: Option<TypeId> = None;
        for &t in &cands {
            if sat_all(self, t) {
                if found.is_some() {
                    return None;
                }
                found = Some(t);
            }
        }
        let inner_ty = found?;
        if is_ref {
            Some(self.sema.types.intern_ref(is_mut, inner_ty))
        } else {
            Some(inner_ty)
        }
    }

    pub(super) fn propagate_trait_bound_args(
        &mut self,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
    ) {
        for gp in generics {
            let GenericParam::Type {
                name,
                trait_bound_args,
                ..
            } = gp
            else {
                continue;
            };
            let Some(&bound_ty) = inf_types.get(name) else {
                continue;
            };
            for (bpath, bargs) in trait_bound_args {
                if bpath.last().map(String::as_str) == Some("Into")
                    && bargs.len() == 1
                    && let GenericArg::Type(bte) = &bargs[0]
                {
                    let before = inf_types.len() + inf_consts.len();
                    self.sema.unify_type_expr(
                        bte, bound_ty, generics, inf_types, inf_consts, tpl_mod, None,
                    );
                    if inf_types.len() + inf_consts.len() == before
                        && let TypeExprKind::Path { segs, args: pargs } = &bte.kind
                        && segs.last().map(String::as_str) == Some("Option")
                        && pargs.len() == 1
                        && let GenericArg::Type(inner_te) = &pargs[0]
                    {
                        self.sema.unify_type_expr(
                            inner_te, bound_ty, generics, inf_types, inf_consts, tpl_mod, None,
                        );
                    }
                    continue;
                }
                let Some(tid) = self.sema.resolve_trait_path(bpath, tpl_mod) else {
                    continue;
                };
                let n = self.sema.trait_impls.len();
                for idx in 0..n {
                    if self.sema.trait_impls[idx].trait_id != Some(tid) {
                        continue;
                    }
                    let imp = self.sema.trait_impls[idx].clone();
                    let Some((_, ref imp_targs)) = imp.block.trait_path else {
                        continue;
                    };
                    if imp_targs.len() != bargs.len() {
                        continue;
                    }
                    let Some(subst) = self.sema.match_impl_target(
                        &imp.block.generics,
                        &imp.block.target,
                        bound_ty,
                        imp.mod_id,
                    ) else {
                        continue;
                    };
                    self.sema.push_subst(subst);
                    let mut resolved_imp_args = Vec::with_capacity(imp_targs.len());
                    for ia in imp_targs {
                        if let GenericArg::Type(ite) = ia {
                            resolved_imp_args
                                .push(self.sema.resolve_type(ite, imp.mod_id, Some(bound_ty)).ok());
                        } else {
                            resolved_imp_args.push(None);
                        }
                    }
                    self.sema.pop_subst();
                    for (ba, ria) in bargs.iter().zip(resolved_imp_args.iter()) {
                        if let (GenericArg::Type(bte), Some(ct)) = (ba, *ria) {
                            self.sema.unify_type_expr(
                                bte, ct, generics, inf_types, inf_consts, tpl_mod, None,
                            );
                        }
                    }
                    break;
                }
            }
        }
    }

    pub(super) fn auto_deref_all(&self, mut e: HirExpr) -> HirExpr {
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(e.ty)
            && !self.sema.types.is_unsized(*inner)
        {
            let inner = *inner;
            e = HirExpr {
                ty: inner,
                span: e.span,
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(e),
                },
            };
        }
        e
    }

    pub(super) fn find_ref_aware_trait_method(
        &mut self,
        self_ty: TypeId,
        method: &str,
        arg_ty: TypeId,
        require_self_param: bool,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        let lookup = |this: &mut Self, ty: TypeId| {
            let cand = if require_self_param {
                this.sema
                    .find_trait_impl_method_ex(self_ty, method, None, &[ty], true)
            } else {
                this.sema
                    .find_trait_impl_method_with_trait_args(self_ty, method, None, &[ty])
            };
            cand.filter(|c| matches!(c.2.params.first(), Some(FnParam::SelfParam { .. })))
        };
        let inner_cand = self
            .sema
            .types
            .deref_inner(arg_ty)
            .and_then(|inner| lookup(self, inner));
        if let Some(ref ic) = inner_cand
            && matches!(
                ic.2.params.get(1),
                Some(FnParam::Typed { ty, .. }) if matches!(ty.kind, TypeExprKind::Ref { .. })
            )
        {
            return inner_cand;
        }
        lookup(self, arg_ty).or(inner_cand)
    }

    pub(super) fn call_iterator_trait_method(
        &mut self,
        hrecv: HirExpr,
        recv_span: Span,
        trait_id: TraitId,
        method: &str,
        span: Span,
    ) -> Option<Result<HirExpr, RustError>> {
        let mut candidates = vec![hrecv.ty];
        let mut cur = hrecv.ty;
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(cur).clone() {
            if self.sema.types.is_unsized(inner) {
                break;
            }
            candidates.push(inner);
            cur = inner;
        }
        for target in candidates {
            if let Some(&fid) =
                self.sema
                    .local_trait_impl_methods
                    .get(&(target, trait_id, String::from(method)))
            {
                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                if let Some((want_ref, want_mut)) = sig.self_param
                    && sig.params.len() == 1
                {
                    let self_arg = match self.coerce_self_receiver(
                        hrecv,
                        recv_span,
                        target,
                        want_ref,
                        want_mut,
                        sig.params[0],
                    ) {
                        Ok(a) => a,
                        Err(e) => return Some(Err(e)),
                    };
                    return Some(Ok(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: fid,
                            args: vec![self_arg],
                        },
                        ty: sig.ret,
                        span,
                    }));
                }
            }
            if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                .sema
                .find_trait_impl_method(target, method, Some(trait_id))
                && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
            {
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                return Some(self.call_generic_fn_or_method(
                    MonoFnKey::TraitMethod {
                        impl_idx,
                        method_name: String::from(method),
                    },
                    fn_mod,
                    fn_file,
                    Some(target),
                    &impl_generics,
                    Some(&impl_subst),
                    &fdecl,
                    &fattrs,
                    &[],
                    Some((hrecv, recv_span)),
                    &[],
                    None,
                    span,
                ));
            }
        }
        None
    }
}
