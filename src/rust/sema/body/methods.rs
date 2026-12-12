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
use crate::rust::sema::Sema;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    expr_needs_inference_hint, is_bare_none_path, is_untyped_int_expr, is_untyped_num_lit,
    replace_self_type_expr,
};

fn fn_param_is_mut_self(p: &FnParam) -> bool {
    match p {
        FnParam::SelfParam { is_ref, is_mut, .. } => *is_ref && *is_mut,
        FnParam::Typed { ty, .. } => matches!(ty.kind, TypeExprKind::Ref { mutable: true, .. }),
    }
}

fn expr_is_pure_index_arg(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Path { .. }
        | ExprKind::IntLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::CharLit(_) => true,
        ExprKind::Cast { expr: inner, .. }
        | ExprKind::Unary { expr: inner, .. }
        | ExprKind::Field { base: inner, .. } => expr_is_pure_index_arg(inner),
        ExprKind::Binary { lhs, rhs, .. } => {
            expr_is_pure_index_arg(lhs) && expr_is_pure_index_arg(rhs)
        }
        _ => false,
    }
}

fn expr_is_pure_place_ast(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Path { .. } => true,
        ExprKind::Field { base: inner, .. }
        | ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } => expr_is_pure_place_ast(inner),
        ExprKind::Index { base, index } => {
            expr_is_pure_place_ast(base) && expr_is_pure_index_arg(index)
        }
        _ => false,
    }
}

impl<'a> BodyChecker<'a> {
    fn hir_place_has_immut_deref_or_index(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Field { base, .. }
            | HirExprKind::UnionField { base, .. }
            | HirExprKind::Index { base, .. } => self.hir_place_has_immut_deref_or_index(base),
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => self.hir_place_has_immut_deref_or_index(inner),
            HirExprKind::CallDirect { callee, args } => {
                let Some(sig) = self.sema.fn_sigs.get(callee.0 as usize) else {
                    return false;
                };
                if matches!(sig.name.as_str(), "deref" | "index") {
                    return true;
                }
                if matches!(sig.name.as_str(), "as_slice" | "as_str")
                    && let Some(arg0) = args.first()
                {
                    return match &arg0.kind {
                        HirExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: recv,
                        } => self.hir_place_has_immut_deref_or_index(recv),
                        _ => self.hir_place_has_immut_deref_or_index(arg0),
                    };
                }
                false
            }
            _ => false,
        }
    }

    fn peek_deref_target_ty(&mut self, ty: TypeId) -> Option<TypeId> {
        let target_ty = match self.sema.types.get(ty).clone() {
            TypeKind::Ref { inner, .. }
                if self.sema.types.is_unsized(inner)
                    && !matches!(
                        self.sema.types.get(inner),
                        TypeKind::Str | TypeKind::Slice(_) | TypeKind::DynTrait(_)
                    ) =>
            {
                inner
            }
            _ => {
                if self.sema.types.deref_inner(ty).is_some()
                    || self.sema.box_inner_ty(ty).is_some()
                    || self.sema.rc_inner_ty(ty).is_some()
                    || self.sema.vec_elem_ty(ty).is_some()
                    || self.sema.is_string_ty(ty)
                {
                    return None;
                }
                ty
            }
        };
        let dtid = self.sema.core_trait_id("ops", "Deref")?;
        self.sema
            .resolve_assoc_type(target_ty, Some(dtid), "Target")
    }

    fn method_needs_mut_self(&mut self, ty: TypeId, method: &str) -> bool {
        let mut cur = ty;
        for _ in 0..5 {
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(cur).clone() {
                cur = inner;
            }
            if let Some(&fid) = self.sema.inherent_methods.get(&(cur, String::from(method))) {
                return self
                    .sema
                    .fn_sigs
                    .get(fid.0 as usize)
                    .and_then(|s| s.params.first())
                    .is_some_and(|&p0| {
                        matches!(self.sema.types.get(p0), TypeKind::Ref { mutable: true, .. })
                    });
            }
            if let Some((_, _, fdecl, _, _, _)) = self.sema.find_generic_impl_method(cur, method) {
                return fdecl.params.first().is_some_and(fn_param_is_mut_self);
            }
            if matches!(
                self.sema.types.get(cur),
                TypeKind::Slice(_) | TypeKind::Str | TypeKind::Array { .. }
            ) && super::builtins::is_mut_slice_or_str_method(method)
            {
                return true;
            }
            if let Some((_, _, fdecl, _, _, _)) =
                self.sema.find_trait_impl_method(cur, method, None)
            {
                return fdecl.params.first().is_some_and(fn_param_is_mut_self);
            }
            if matches!(self.sema.types.get(cur), TypeKind::Slice(_)) {
                let mr = self.sema.types.intern_ref(true, cur);
                if let Some((_, _, fdecl, _, _, _)) =
                    self.sema.find_trait_impl_method(mr, method, None)
                {
                    return fdecl.params.first().is_some_and(fn_param_is_mut_self);
                }
            }
            if let TypeKind::DynTrait(dt) = self.sema.types.get(cur).clone()
                && let Some(tr) = self.sema.traits.get(dt.trait_id)
            {
                return tr
                    .decl
                    .items
                    .iter()
                    .find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == method => {
                            Some(f.params.first().is_some_and(fn_param_is_mut_self))
                        }
                        _ => None,
                    })
                    .unwrap_or(false);
            }
            if let Some(box_in) = self.sema.box_inner_ty(cur) {
                cur = box_in;
                continue;
            }
            if self.sema.rc_inner_ty(cur).is_some() {
                return false;
            }
            if let Some(elem) = self.sema.vec_elem_ty(cur) {
                cur = self.sema.types.intern_slice(elem);
                continue;
            }
            if self.sema.is_string_ty(cur) {
                cur = TY_STR;
                continue;
            }
            if let Some(next) = self.peek_deref_target_ty(cur)
                && next != cur
            {
                cur = next;
                continue;
            }
            break;
        }
        false
    }

    fn receiver_is_option_like(&mut self, expr: &Expr) -> bool {
        if let Some(ty) = self.quick_infer_expr_ty(expr)
            && let Some((gid, _)) = self.sema.mono_type_origin.get(&ty)
            && Some(*gid) == self.sema.core_option_gid()
        {
            return true;
        }
        if let ExprKind::MethodCall {
            receiver, method, ..
        } = &expr.kind
        {
            if matches!(
                method.as_str(),
                "get"
                    | "get_mut"
                    | "first"
                    | "last"
                    | "pop"
                    | "next"
                    | "next_back"
                    | "find"
                    | "find_map"
                    | "position"
                    | "rposition"
                    | "min"
                    | "max"
                    | "min_by"
                    | "max_by"
                    | "min_by_key"
                    | "max_by_key"
                    | "ok"
                    | "err"
                    | "take"
                    | "strip_prefix"
                    | "strip_suffix"
                    | "checked_add"
                    | "checked_sub"
                    | "checked_mul"
                    | "checked_div"
            ) {
                return true;
            }
            if matches!(
                method.as_str(),
                "map"
                    | "and_then"
                    | "or"
                    | "or_else"
                    | "filter"
                    | "inspect"
                    | "cloned"
                    | "copied"
                    | "then"
                    | "then_some"
            ) {
                return matches!(method.as_str(), "then" | "then_some")
                    || self.receiver_is_option_like(receiver);
            }
        }
        false
    }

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
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(rty).clone()
                && (inner == base_ty
                    || matches!(
                        (self.sema.types.get(inner), self.sema.types.get(base_ty)),
                        (TypeKind::Array { .. }, TypeKind::Slice(_))
                    ))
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
                let ref_ty = self.sema.types.intern_ref(want_mut, rty);
                let addr = HirExpr {
                    kind: HirExprKind::Unary {
                        op: if want_mut {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(hrecv),
                    },
                    ty: ref_ty,
                    span: recv_span,
                };
                self.coerce_expr(addr, target_ref)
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

        // 0b. Calling a `&mut` method on `base[a..b]` (e.g. `v[i..].rotate_left(1)` or `self[i..].as_mut_ptr()`).
        if matches!(
            method,
            "iter_mut"
                | "as_mut_ptr"
                | "reverse"
                | "swap"
                | "copy_from_slice"
                | "clone_from_slice"
                | "as_chunks_mut"
                | "copy_within"
                | "fill"
                | "fill_with"
                | "sort"
                | "sort_by"
                | "sort_by_key"
                | "sort_by_cached_key"
                | "sort_unstable"
                | "sort_unstable_by"
                | "sort_unstable_by_key"
                | "rotate_left"
                | "rotate_right"
                | "get_mut"
                | "get_unchecked_mut"
                | "first_mut"
                | "last_mut"
                | "split_first_mut"
                | "split_last_mut"
                | "split_at_mut"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
                | "split_mut"
                | "chunks_mut"
                | "chunks_exact_mut"
                | "rchunks_mut"
                | "rchunks_exact_mut"
                | "write_byte"
        ) && let ExprKind::Index { base, index } = &receiver.kind
        {
            let hrecv = if let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &index.kind
            {
                self.check_slice_expr(
                    base,
                    start.as_deref(),
                    end.as_deref(),
                    *inclusive,
                    true,
                    None,
                    receiver.span,
                )?
            } else {
                self.check_mut_place_expr(receiver)?
            };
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

        let recv_exp =
            self.infer_method_recv_expected(receiver, method, ty_args, args, expected, span);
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
        let mut hrecv = if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && let Some(item_ty) = self.infer_collect_elem_ty(receiver, ty_args, expected)
        {
            self.check_iter_expr_with_item_hint(receiver, item_ty)?
        } else if recv_exp.is_none()
            && method == "chain"
            && ty_args.is_empty()
            && args.len() == 1
            && (expr_needs_inference_hint(receiver) || self.expr_has_unbound_generic_ret(receiver))
            && let Some(other_item) = self
                .infer_for_iter_elem_ty(&args[0], false)
                .or_else(|| {
                    let oty = self.quick_infer_expr_ty(&args[0])?;
                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                    self.sema.resolve_assoc_type(oty, Some(it_tid), "Item")
                })
                .or_else(|| {
                    let exp_ty = eff_expected?;
                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                    self.sema.resolve_assoc_type(exp_ty, Some(it_tid), "Item")
                })
        {
            self.check_iter_expr_with_item_hint(receiver, other_item)?
        } else if recv_exp.is_none()
            && ty_args.is_empty()
            && {
                fn iter_chain_has_untyped_root(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Range { start, end, .. } => {
                            start.as_deref().is_some_and(is_untyped_int_expr)
                                || end.as_deref().is_some_and(is_untyped_int_expr)
                        }
                        ExprKind::Array(es) => es.is_empty() || es.iter().any(is_untyped_int_expr),
                        ExprKind::ArrayRepeat { value, .. } => is_untyped_int_expr(value),
                        ExprKind::MethodCall {
                            receiver: r,
                            method: m,
                            ..
                        } if matches!(
                            m.as_str(),
                            "filter"
                                | "inspect"
                                | "take"
                                | "skip"
                                | "rev"
                                | "cycle"
                                | "peekable"
                                | "fuse"
                                | "step_by"
                                | "into_iter"
                        ) =>
                        {
                            iter_chain_has_untyped_root(r)
                        }
                        _ => false,
                    }
                }
                iter_chain_has_untyped_root(receiver)
            }
            && let Some(item_ty) = {
                let (c_arg, pidx, by_ref) = match method {
                    "map" | "flat_map" | "filter_map" | "for_each" | "any" | "all" | "find_map"
                    | "position" | "try_for_each" => (args.first(), 0usize, false),
                    "filter" | "find" | "inspect" | "min_by_key" | "max_by_key" => {
                        (args.first(), 0usize, true)
                    }
                    "fold" | "try_fold" => (args.get(1), 1usize, false),
                    _ => (None, 0usize, false),
                };
                c_arg.and_then(|ca| {
                    let ExprKind::Closure { params, body, .. } = &ca.kind else {
                        return None;
                    };
                    let cp = params.get(pidx)?;
                    let (pname, peeled_pat_ref) = match &cp.pat.kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => (name.as_str(), false),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => (name.as_str(), true),
                            _ => return None,
                        },
                        _ => return None,
                    };
                    let raw = self.scan_expr_for_var_hint(pname, body)?;
                    let it = if by_ref && !peeled_pat_ref {
                        self.sema.types.deref_inner(raw).unwrap_or(raw)
                    } else {
                        raw
                    };
                    (!self.sema.types.is_unsized(it)).then_some(it)
                })
            }
        {
            self.check_iter_expr_with_item_hint(receiver, item_ty)?
        } else {
            self.check_expr(receiver, recv_exp)?
        };
        if self.hir_place_has_immut_deref_or_index(&hrecv)
            && expr_is_pure_place_ast(receiver)
            && self.hir_place_is_mutable(&hrecv)
            && self.method_needs_mut_self(hrecv.ty, method)
        {
            hrecv = self.check_mut_place_expr(receiver)?;
        }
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

    #[inline(never)]
    fn infer_method_recv_expected(
        &mut self,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypeId> {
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
                "filter"
                    | "map"
                    | "for_each"
                    | "any"
                    | "all"
                    | "find"
                    | "find_map"
                    | "flat_map"
                    | "filter_map"
                    | "position"
                    | "rposition"
                    | "min_by_key"
                    | "max_by_key"
                    | "inspect"
            )
            && args.len() == 1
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
            let is_ref_elem_method = matches!(
                method,
                "filter" | "find" | "min_by_key" | "max_by_key" | "inspect"
            );
            if let Some(cname) = cname
                && let Some(raw_ht) = self.scan_expr_for_var_hint(cname, cbody)
                && let ht = if is_ref_elem_method {
                    self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                } else {
                    raw_ht
                }
                && self.sema.types.is_int(ht)
            {
                if let ExprKind::Range {
                    start: Some(lo),
                    end,
                    inclusive,
                } = &receiver.kind
                    && is_untyped_int_expr(lo)
                    && end.as_deref().is_none_or(is_untyped_int_expr)
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                    && let rname = match (end.is_some(), *inclusive) {
                        (true, true) => "RangeInclusive",
                        (true, false) => "Range",
                        (false, false) => "RangeFrom",
                        _ => "",
                    }
                    && !rname.is_empty()
                    && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
                    && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ht)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rty);
                } else if let ExprKind::MethodCall {
                    receiver: arr_expr,
                    method: inner_m,
                    ty_args: inner_ta,
                    args: inner_args,
                } = &receiver.kind
                    && inner_m == "into_iter"
                    && inner_ta.is_empty()
                    && inner_args.is_empty()
                    && let ExprKind::Array(es) = &arr_expr.kind
                    && !es.is_empty()
                    && es.iter().all(is_untyped_int_expr)
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&arr_mod) = self.sema.modules[cm].submodules.get("array")
                    && let Some(&igid) = self.sema.modules[arr_mod].generic_types.get("IntoIter")
                    && let Ok(ity) = self.sema.instantiate_generic_type_mono(
                        igid,
                        vec![MonoArg::Type(ht), MonoArg::Const(es.len() as i128)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(ity);
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "context" | "with_context" | "map_err")
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, ty_args: rta, .. }
                    if rm == "parse" && rargs.is_empty() && rta.is_empty()
            )
        {
            let ok_ty = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
                .or(self.try_ok_hint);
            if let Some(ok_t) = ok_ty
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(TY_UNIT)],
                    span,
                )
            {
                recv_exp = Some(rty);
            }
        }
        if recv_exp.is_none()
            && let Some(ctor_gid) = self.extract_unannotated_ctor_gid(receiver)
            && let Some(unique_ty) =
                self.find_unique_concrete_trait_target_for_method(ctor_gid, method, None)
        {
            recv_exp = Some(unique_ty);
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && is_bare_none_path(receiver)
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
        {
            recv_exp = Some(exp_ty);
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
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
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
                let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Array(elem_te, _),
                    ..
                })) = first_targ
                else {
                    continue;
                };
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &imp_target,
                    exp_ty,
                    &imp_generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                if let Some(resolved_target) =
                    self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    && resolved_target == exp_ty
                    && let Some(elem_ty) = self.try_resolve_under(
                        &elem_te,
                        imp_mod,
                        Some(exp_ty),
                        None,
                        &inf_t,
                        &inf_c,
                    )
                {
                    recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
                    break;
                }
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            if is_untyped_int_expr(receiver) {
                if self.sema.types.is_int(exp_ty) {
                    recv_exp = Some(exp_ty);
                } else {
                    for cand in [
                        TY_I32, TY_USIZE, TY_U32, TY_I64, TY_U64, TY_U8, TY_I8, TY_U16, TY_I16,
                        TY_ISIZE, TY_U128, TY_I128,
                    ] {
                        if self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                exp_ty,
                                "from",
                                Some(from_tid),
                                &[cand],
                            )
                            .is_some()
                        {
                            recv_exp = Some(cand);
                            break;
                        }
                    }
                }
            } else if let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &receiver.kind
                && (start.as_deref().is_some_and(is_untyped_int_expr)
                    || end.as_deref().is_some_and(is_untyped_int_expr))
                && let Some(cm) = self.sema.core_mod_id
                && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            {
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => Some("Range"),
                    (true, true, true) => Some("RangeInclusive"),
                    (true, false, false) => Some("RangeFrom"),
                    (false, true, false) => Some("RangeTo"),
                    (false, true, true) => Some("RangeToInclusive"),
                    _ => None,
                };
                if let Some(rn) = rname
                    && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rn)
                {
                    for cand in [
                        TY_I32, TY_USIZE, TY_U32, TY_I64, TY_U64, TY_U8, TY_I8, TY_U16, TY_I16,
                        TY_ISIZE,
                    ] {
                        if let Ok(rty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(cand)],
                            receiver.span,
                        ) && self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                exp_ty,
                                "from",
                                Some(from_tid),
                                &[rty],
                            )
                            .is_some()
                        {
                            recv_exp = Some(rty);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "flatten"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && self.receiver_is_option_like(receiver)
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(opt_opt) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(exp_ty)], span)
        {
            recv_exp = Some(opt_opt);
        }
        if recv_exp.is_none()
            && expected.is_none()
            && matches!(method, "or" | "or_else")
            && args.len() == 1
            && expr_needs_inference_hint(receiver)
        {
            let cand = if method == "or" {
                self.quick_infer_expr_ty(&args[0])
            } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                // `Result::or_else` changes the error type `E -> F`, so only forward
                // `Option<T>` (not `Result<T, F>`) to the receiver.
                self.quick_infer_expr_ty(body).filter(|&ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                })
            } else {
                None
            };
            if cand.is_some() {
                recv_exp = cand;
            }
        }
        if recv_exp.is_none()
            && method == "and_then"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && self.receiver_is_option_like(receiver)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(pt) = self.scan_expr_for_var_hint(cname, cbody)
            && !self.sema.types.is_unsized(pt)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(pt)], span)
        {
            recv_exp = Some(ot);
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::Array(elems) = &receiver.kind
            && !elems.is_empty()
            && elems.iter().all(is_untyped_int_expr)
        {
            let elem_hint = match &args[0].kind {
                ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } if cparams.len() == 1 => {
                    if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    {
                        self.scan_expr_for_var_hint(pname, cbody)
                    } else {
                        None
                    }
                }
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args: a_ty_args,
                } if parent_ty_args.is_empty() && a_ty_args.is_empty() => self
                    .sema
                    .resolve_fn_path(segs, self.mod_id, self.self_ty)
                    .and_then(|fid| {
                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                        (ps.len() == 1).then(|| ps[0])
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vi)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et) if et.variants[vi].fields.len() == 1 => {
                                    Some(et.variants[vi].fields[0].ty)
                                }
                                _ => None,
                            })
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .and_then(|st_ty| match self.sema.types.get(st_ty) {
                                TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                                    Some(st.fields[0].ty)
                                }
                                _ => None,
                            })
                    }),
                _ => None,
            };
            if let Some(et) = elem_hint
                && self.sema.types.is_int(et)
            {
                recv_exp = Some(self.sema.types.intern_array(et, elems.len() as u64));
            }
        }
        if recv_exp.is_none()
            && method == "into_boxed_slice"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(box_inner) = self.sema.box_inner_ty(exp_ty)
            && let TypeKind::Slice(elem) = self.sema.types.get(box_inner).clone()
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], span)
        {
            recv_exp = Some(vty);
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "VecIntoIter"
            && let Some(&MonoArg::Type(elem)) = emargs.first()
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], span)
        {
            recv_exp = Some(vty);
        }
        if recv_exp.is_none()
            && matches!(method, "or" | "or_else" | "xor" | "filter" | "inspect")
            && (is_bare_none_path(receiver)
                || expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver))
        {
            // `Result::or` / `Result::or_else` change the error type `E -> F`,
            // so do not forward a `Result<T, F>` expected type to the receiver.
            let forward_exp = expected.filter(|&et| {
                !(matches!(method, "or" | "or_else")
                    && self
                        .sema
                        .mono_type_origin
                        .get(&et)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_result_gid()))
            });
            recv_exp = forward_exp.or_else(|| {
                if matches!(method, "or" | "xor") {
                    args.first().and_then(|a| self.quick_infer_expr_ty(a))
                } else {
                    None
                }
            });
        }
        if recv_exp.is_none()
            && matches!(method, "cloned" | "copied")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((bgid, bmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[bgid.0 as usize].name == "Bound"
            && bmargs.len() == 1
            && let MonoArg::Type(inner_t) = bmargs[0]
        {
            let ref_t = self.sema.types.intern_ref(false, inner_t);
            if let Ok(bt) =
                self.sema
                    .instantiate_generic_type_mono(bgid, vec![MonoArg::Type(ref_t)], span)
            {
                recv_exp = Some(bt);
            }
        }
        if recv_exp.is_none()
            && method == "transpose"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
        {
            if let (Some(ok_v), Some(err_v)) = (
                et.variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1),
                et.variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1),
            ) && let TypeKind::Enum(inner_et) = self.sema.types.get(ok_v.fields[0].ty).clone()
                && let Some(some_v) = inner_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let (Some(opt_gid), Some(res_gid)) =
                    (self.sema.core_option_gid(), self.sema.core_result_gid())
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![
                        MonoArg::Type(some_v.fields[0].ty),
                        MonoArg::Type(err_v.fields[0].ty),
                    ],
                    span,
                )
                && let Ok(opt_res_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(res_ty)],
                    span,
                )
            {
                recv_exp = Some(opt_res_ty);
            } else if let Some(some_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let TypeKind::Enum(inner_et) = self.sema.types.get(some_v.fields[0].ty).clone()
                && let (Some(ok_v), Some(err_v)) = (
                    inner_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1),
                    inner_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1),
                )
                && let (Some(opt_gid), Some(res_gid)) =
                    (self.sema.core_option_gid(), self.sema.core_result_gid())
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(ok_v.fields[0].ty)],
                    span,
                )
                && let Ok(res_opt_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(opt_ty), MonoArg::Type(err_v.fields[0].ty)],
                    span,
                )
            {
                recv_exp = Some(res_opt_ty);
            }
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
                        if matches!(
                            inner_m.as_str(),
                            "try_into"
                                | "parse"
                                | "map"
                                | "and_then"
                                | "or_else"
                                | "filter"
                                | "get"
                                | "get_mut"
                        )
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if segs.len() >= 2
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && !matches!(
                                        segs.last().map(String::as_str),
                                        Some("Some" | "Ok" | "Err")
                                    )
                        ) && expr_needs_inference_hint(receiver)
                ))
        {
            let is_opt_recv = method != "ok" && self.receiver_is_option_like(receiver);
            if is_opt_recv
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(exp_ty)],
                    span,
                )
            {
                recv_exp = Some(ot);
            } else if let Some(res_gid) = self.sema.core_result_gid() {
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
        }
        if recv_exp.is_none()
            && method == "flatten"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && self.receiver_is_option_like(receiver)
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(opt_opt) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(exp_ty)], span)
        {
            recv_exp = Some(opt_opt);
        }
        if recv_exp.is_none()
            && expected.is_none()
            && matches!(method, "or" | "or_else")
            && args.len() == 1
            && expr_needs_inference_hint(receiver)
        {
            let cand = if method == "or" {
                self.quick_infer_expr_ty(&args[0])
            } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                // `Result::or_else` changes the error type `E -> F`, so only forward
                // `Option<T>` (not `Result<T, F>`) to the receiver.
                self.quick_infer_expr_ty(body).filter(|&ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                })
            } else {
                None
            };
            if cand.is_some() {
                recv_exp = cand;
            }
        }
        if recv_exp.is_none()
            && method == "and_then"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && self.receiver_is_option_like(receiver)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(pt) = self.scan_expr_for_var_hint(cname, cbody)
            && !self.sema.types.is_unsized(pt)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(pt)], span)
        {
            recv_exp = Some(ot);
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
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
            } else if segs.len() == 2
                && matches!(
                    segs[1].as_str(),
                    "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
                )
                && let Some(prim) =
                    self.sema
                        .resolve_type_path(&segs[..1], self.mod_id, self.self_ty)
                && self.sema.types.is_numeric(prim)
            {
                let n = self.sema.types.size_of(prim);
                Some(self.sema.types.intern_array(TY_U8, n))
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
                if self.receiver_is_option_like(receiver)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    recv_exp = self
                        .sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(p0)], span)
                        .ok();
                } else {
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
                                .instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(p0)],
                                    span,
                                )
                                .ok();
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let ExprKind::MethodCall {
                receiver: inner_iter,
                ..
            } = &receiver.kind
            && let Some(iter_ty) = self.quick_infer_expr_ty(inner_iter)
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(iter_ty, Some(iter_tid), "Item")
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let inner_ty = match &cparams[0].pat.kind {
                PatKind::Tuple { elems, .. } if !elems.is_empty() => {
                    Some(self.sema.types.intern_tuple(vec![item_ty; elems.len()]))
                }
                PatKind::Slice {
                    prefix,
                    rest: None,
                    suffix,
                } => Some(
                    self.sema
                        .types
                        .intern_array(item_ty, (prefix.len() + suffix.len()) as u64),
                ),
                _ => None,
            };
            if let Some(it) = inner_ty
                && let Ok(ot) =
                    self.sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(it)], span)
            {
                recv_exp = Some(ot);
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
                        if matches!(
                            inner_m.as_str(),
                            "try_into"
                                | "parse"
                                | "map"
                                | "and_then"
                                | "or_else"
                                | "filter"
                                | "get"
                                | "get_mut"
                        )
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if segs.len() >= 2
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && !matches!(
                                        segs.last().map(String::as_str),
                                        Some("Some" | "Ok" | "Err")
                                    )
                        ) && expr_needs_inference_hint(receiver)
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
                let ret_replaced = replace_self_type_expr(&ret_te, &imp_target);
                self.sema.unify_type_expr(
                    &ret_replaced,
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
        let try_ok = self.try_ok_hint.take();
        if recv_exp.is_none()
            && let Some(ok_ty) = try_ok
        {
            if method == "map_err"
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(TY_UNIT)],
                        span,
                    )
                    .ok();
            } else if matches!(method, "ok_or" | "ok_or_else")
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_ty)], span)
                    .ok();
            }
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && let Some(&MonoArg::Type(inner_iter)) = emargs.first()
        {
            let ename = self.sema.generic_types[egid.0 as usize].name.as_str();
            let matches_adaptor = matches!(
                (method, ename),
                ("take", "Take")
                    | ("skip", "Skip")
                    | ("rev", "Rev")
                    | ("cycle", "Cycle")
                    | ("peekable", "Peekable")
                    | ("fuse", "Fuse")
                    | ("copied", "Copied")
                    | ("cloned", "Cloned")
                    | ("enumerate", "Enumerate")
            );
            if matches_adaptor {
                recv_exp = Some(inner_iter);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "iter" | "iter_mut")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && matches!(
                self.sema.generic_types[egid.0 as usize].name.as_str(),
                "SliceIter" | "SliceIterMut"
            )
            && let Some(&MonoArg::Type(elem_ty)) = emargs.first()
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "IntoIter"
            && emargs.len() == 2
            && let (MonoArg::Type(elem_ty), MonoArg::Const(n)) = (&emargs[0], &emargs[1])
            && matches!(receiver.kind, ExprKind::Array(_))
        {
            recv_exp = Some(self.sema.types.intern_array(*elem_ty, *n as u64));
        }
        if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && let ExprKind::MethodCall {
                receiver: inner_recv,
                method: inner_m,
                args: inner_args,
                ..
            } = &receiver.kind
            && inner_m == "into_iter"
            && inner_args.is_empty()
            && matches!(&inner_recv.kind, ExprKind::Array(es) if es.is_empty())
        {
            let target_b = expected.or_else(|| {
                if let Some(GenericArg::Type(te)) = ty_args.first() {
                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                } else {
                    None
                }
            });
            if let Some(b_ty) = target_b
                && let Some(fi_tid) = self.sema.core_trait_id("iter", "FromIterator")
            {
                let mut found_elem = None;
                for idx in 0..self.sema.trait_impls.len() {
                    if self.sema.trait_impls[idx].trait_id != Some(fi_tid) {
                        continue;
                    }
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_block = self.sema.trait_impls[idx].block.clone();
                    if let Some(subst) = self.sema.match_impl_target(
                        &imp_block.generics,
                        &imp_block.target,
                        b_ty,
                        imp_mod,
                    ) && let Some((_, ref targs)) = imp_block.trait_path
                        && let Some(GenericArg::Type(elem_te)) = targs.first()
                    {
                        self.sema.push_subst(subst);
                        let et = self.sema.resolve_type(elem_te, imp_mod, Some(b_ty)).ok();
                        self.sema.pop_subst();
                        if let Some(et) = et {
                            found_elem = Some(et);
                            break;
                        }
                    }
                }
                if let Some(elem_ty) = found_elem
                    && let Some(arr_iter_gid) = self.sema.resolve_generic_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("array"),
                            String::from("IntoIter"),
                        ],
                        self.mod_id,
                    )
                    && let Ok(ity) = self.sema.instantiate_generic_type_mono(
                        arr_iter_gid,
                        vec![MonoArg::Type(elem_ty), MonoArg::Const(0)],
                        span,
                    )
                {
                    recv_exp = Some(ity);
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
        if recv_exp.is_none()
            && method == "to_vec"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(elem_ty) = self.sema.vec_elem_ty(exp_ty)
        {
            match &receiver.kind {
                ExprKind::Array(es) => {
                    recv_exp = Some(self.sema.types.intern_array(elem_ty, es.len() as u64));
                }
                ExprKind::Unary {
                    op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                    expr,
                } => {
                    if let ExprKind::Array(es) = &expr.kind {
                        let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
                        recv_exp = Some(
                            self.sema
                                .types
                                .intern_ref(*op == UnaryOp::AddrOfMut, arr_ty),
                        );
                    }
                }
                _ => {}
            }
        }
        if recv_exp.is_none() && is_untyped_int_expr(receiver) {
            recv_exp = self.infer_int_ty_for_method(method);
        }
        recv_exp
    }

    fn infer_collect_elem_ty(
        &mut self,
        receiver: &Expr,
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let target_b = expected.or_else(|| {
            if let Some(GenericArg::Type(te)) = ty_args.first()
                && !super::ast_util::type_expr_has_infer(te)
            {
                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
            } else {
                None
            }
        })?;
        if let Some(elem) = self.sema.vec_elem_ty(target_b) {
            return Some(elem);
        }
        if let Some((ogid, margs)) = self.sema.mono_type_origin.get(&target_b).cloned() {
            if Some(ogid) == self.sema.core_option_gid() {
                if let Some(&MonoArg::Type(v_ty)) = margs.first()
                    && let Some(a_ty) = self.infer_collect_elem_ty(receiver, &[], Some(v_ty))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(a_ty)],
                            receiver.span,
                        )
                        .ok();
                }
                return None;
            }
            if Some(ogid) == self.sema.core_result_gid() {
                if margs.len() == 2
                    && let (MonoArg::Type(v_ty), MonoArg::Type(e_ty)) = (&margs[0], &margs[1])
                    && let Some(a_ty) = self.infer_collect_elem_ty(receiver, &[], Some(*v_ty))
                {
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(a_ty), MonoArg::Type(*e_ty)],
                            receiver.span,
                        )
                        .ok();
                }
                return None;
            }
        }
        if let Some(fi_tid) = self.sema.core_trait_id("iter", "FromIterator") {
            let mut cands: Vec<TypeId> = Vec::new();
            for idx in 0..self.sema.trait_impls.len() {
                if self.sema.trait_impls[idx].trait_id != Some(fi_tid) {
                    continue;
                }
                let imp_mod = self.sema.trait_impls[idx].mod_id;
                let imp_block = self.sema.trait_impls[idx].block.clone();
                if let Some(subst) = self.sema.match_impl_target(
                    &imp_block.generics,
                    &imp_block.target,
                    target_b,
                    imp_mod,
                ) && let Some((_, ref targs)) = imp_block.trait_path
                    && let Some(GenericArg::Type(elem_te)) = targs.first()
                {
                    self.sema.push_subst(subst);
                    let et = self
                        .sema
                        .resolve_type(elem_te, imp_mod, Some(target_b))
                        .ok();
                    self.sema.pop_subst();
                    if let Some(t) = et
                        && !cands.contains(&t)
                    {
                        cands.push(t);
                    }
                }
            }
            if cands.len() == 1 {
                return Some(cands[0]);
            }
            if cands.len() > 1 {
                // Disambiguate when a collection implements `FromIterator` for multiple item
                // types (e.g. `Punctuated<T, P>` for both `T` and `Pair<T, P>`).
                let inner_item_expr = match &receiver.kind {
                    ExprKind::MethodCall {
                        receiver: r,
                        method,
                        args,
                        ..
                    } if method == "into_iter" && args.is_empty() => match &r.kind {
                        ExprKind::Call { callee, args: ca }
                            if ca.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Some")
                                ) =>
                        {
                            Some(&ca[0])
                        }
                        _ => Some(r.as_ref()),
                    },
                    _ => None,
                };
                if let Some(ie) = inner_item_expr {
                    let item_gid = match &ie.kind {
                        ExprKind::Call { callee, .. } => match &callee.kind {
                            ExprKind::Path { segs, .. } => self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                .map(|(g, _)| g)
                                .or_else(|| self.sema.resolve_generic_type_path(segs, self.mod_id)),
                            _ => None,
                        },
                        ExprKind::Path { segs, .. } => self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                            .map(|(g, _)| g),
                        _ => None,
                    };
                    if let Some(igid) = item_gid
                        && let Some(&matched) = cands.iter().find(|&&ct| {
                            self.sema
                                .mono_type_origin
                                .get(&ct)
                                .is_some_and(|(og, _)| *og == igid)
                        })
                    {
                        return Some(matched);
                    }
                    if let Some(qt) = self.quick_infer_expr_ty(ie)
                        && cands.contains(&qt)
                    {
                        return Some(qt);
                    }
                }
                return None;
            }
        }
        self.sema
            .core_trait_id("iter", "IntoIterator")
            .and_then(|iitid| self.sema.resolve_assoc_type(target_b, Some(iitid), "Item"))
    }

    fn infer_closure_param_ty_from_ret(
        &mut self,
        pat: &Pat,
        body: &Expr,
        ret_ty: TypeId,
    ) -> Option<TypeId> {
        fn collect_expr_bindings(
            sema: &Sema,
            expr: &Expr,
            ty: TypeId,
            out: &mut BTreeMap<String, TypeId>,
        ) {
            match &expr.kind {
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() => {
                    out.entry(segs[0].clone()).or_insert(ty);
                }
                ExprKind::Tuple(es) => {
                    if let TypeKind::Tuple(ts) = sema.types.get(ty)
                        && ts.elems.len() == es.len()
                    {
                        for (e, &t) in es.iter().zip(ts.elems.iter()) {
                            collect_expr_bindings(sema, e, t, out);
                        }
                    }
                }
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr: inner,
                } => {
                    if let TypeKind::Ref { inner: it, .. } = *sema.types.get(ty) {
                        collect_expr_bindings(sema, inner, it, out);
                    }
                }
                _ => {}
            }
        }
        fn build_pat_ty(
            sema: &mut Sema,
            pat: &Pat,
            map: &BTreeMap<String, TypeId>,
        ) -> Option<TypeId> {
            match &pat.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => map.get(name).copied(),
                PatKind::Tuple { elems, .. } => {
                    let mut tys = Vec::with_capacity(elems.len());
                    for p in elems {
                        tys.push(build_pat_ty(sema, p, map)?);
                    }
                    Some(sema.types.intern_tuple(tys))
                }
                _ => None,
            }
        }
        let mut map = BTreeMap::new();
        collect_expr_bindings(self.sema, body, ret_ty, &mut map);
        if map.is_empty() {
            return None;
        }
        build_pat_ty(self.sema, pat, &map)
    }

    pub(super) fn check_iter_expr_with_item_hint(
        &mut self,
        expr: &Expr,
        item_ty: TypeId,
    ) -> Result<HirExpr, RustError> {
        if let Some(hint) = self.infer_iter_expr_hint(expr, item_ty) {
            return self.check_expr(expr, Some(hint));
        }
        if let ExprKind::If { then_blk, .. } | ExprKind::IfLet { then_blk, .. } = &expr.kind
            && let Some(Expr {
                kind: ExprKind::Array(es),
                ..
            }) = then_blk.tail.as_deref()
            && !es.is_empty()
            && es.iter().any(is_untyped_int_expr)
            && self.sema.types.is_int(item_ty)
        {
            let arr_ty = self.sema.types.intern_array(item_ty, es.len() as u64);
            return self.check_expr(expr, Some(arr_ty));
        }
        if let ExprKind::Block {
            block, label: None, ..
        } = &expr.kind
            && let Some(tail_e) = block.tail.as_deref()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &tail_e.kind
            && segs.len() == 1
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && !block.stmts.is_empty()
            && block.stmts.iter().all(|st| {
                matches!(
                    &st.kind,
                    StmtKind::Let {
                        pat: Pat { kind: PatKind::Ident { name, subpat: None, .. }, .. },
                        ty: None,
                        init: Some(_),
                        else_blk: None,
                    } if name == &segs[0]
                )
            })
        {
            self.push_scope();
            let res = (|| -> Result<HirExpr, RustError> {
                let mut hstmts = Vec::with_capacity(block.stmts.len());
                for st in &block.stmts {
                    if let StmtKind::Let {
                        pat,
                        init: Some(ie),
                        ..
                    } = &st.kind
                    {
                        let hinit = self.check_iter_expr_with_item_hint(ie, item_ty)?;
                        let hpat = self.check_pat(pat, hinit.ty)?;
                        hstmts.push(HirStmt::Let {
                            pat: hpat,
                            init: Some(hinit),
                            span: st.span,
                        });
                    }
                }
                let htail = self.check_expr(tail_e, None)?;
                let ty = htail.ty;
                Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: hstmts,
                            tail: Some(Box::new(htail)),
                            ty,
                            span: block.span,
                        },
                    },
                    ty,
                    span: expr.span,
                })
            })();
            self.pop_scope();
            return res;
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            args,
        } = &expr.kind
            && ty_args.is_empty()
        {
            if method == "map" && args.len() == 1 {
                let in_item_hint = if let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                {
                    self.infer_closure_param_ty_from_ret(&params[0].pat, body, item_ty)
                } else {
                    None
                };
                let hrecv = if let Some(in_ty) = in_item_hint {
                    self.check_iter_expr_with_item_hint(receiver, in_ty)?
                } else {
                    self.check_expr(receiver, None)?
                };
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.expected_closure_sig = prev_csig;
                return res;
            }
            if method == "zip"
                && args.len() == 1
                && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                && ts.elems.len() == 2
            {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, ts.elems[0])?;
                let prev_arg0 = self.pending_arg0_hint.take();
                self.pending_arg0_hint = Some(super::PendingArgHint::IterItem(ts.elems[1]));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.pending_arg0_hint = prev_arg0;
                return res;
            }
            if method == "chain" && args.len() == 1 {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, item_ty)?;
                let prev_arg0 = self.pending_arg0_hint.take();
                self.pending_arg0_hint = Some(super::PendingArgHint::IterItem(item_ty));
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
                self.pending_arg0_hint = prev_arg0;
                return res;
            }
            if method == "into_iter"
                && args.is_empty()
                && self.receiver_is_option_like(receiver)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    receiver.span,
                )
            {
                let hrecv = self.check_expr(receiver, Some(opt_ty))?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if matches!(
                method.as_str(),
                "filter"
                    | "inspect"
                    | "take"
                    | "skip"
                    | "rev"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "step_by"
            ) || (method == "into_iter"
                && args.is_empty()
                && (matches!(receiver.kind, ExprKind::Range { .. })
                    || self.infer_iter_expr_hint(receiver, item_ty).is_some()))
            {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, item_ty)?;
                return self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
        }
        if let ExprKind::Call { callee, args } = &expr.kind {
            if args.len() == 2
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(last) = segs.last().map(String::as_str)
            {
                if last == "map" {
                    let in_item_hint = if let ExprKind::Closure { params, body, .. } = &args[1].kind
                        && params.len() == 1
                    {
                        self.infer_closure_param_ty_from_ret(&params[0].pat, body, item_ty)
                    } else {
                        None
                    };
                    let hrecv = if let Some(in_ty) = in_item_hint {
                        self.check_iter_expr_with_item_hint(&args[0], in_ty)?
                    } else {
                        self.check_expr(&args[0], None)?
                    };
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                    let res = self.check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        "map",
                        &[],
                        &args[1..],
                        None,
                        expr.span,
                        0,
                    );
                    self.expected_closure_sig = prev_csig;
                    return res;
                }
                if last == "zip"
                    && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                    && ts.elems.len() == 2
                {
                    let hrecv = self.check_iter_expr_with_item_hint(&args[0], ts.elems[0])?;
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::PendingArgHint::IterItem(ts.elems[1]));
                    let res = self.check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        "zip",
                        &[],
                        &args[1..],
                        None,
                        expr.span,
                        0,
                    );
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if last == "chain" {
                    let hrecv = self.check_iter_expr_with_item_hint(&args[0], item_ty)?;
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::PendingArgHint::IterItem(item_ty));
                    let res = self.check_method_call_on_hir(
                        hrecv,
                        args[0].span,
                        "chain",
                        &[],
                        &args[1..],
                        None,
                        expr.span,
                        0,
                    );
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
            }
            if args.len() == 1 {
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("repeat")
                {
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::PendingArgHint::Type(item_ty));
                    let res = self.check_expr(expr, None);
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("repeat_with")
                    && matches!(args[0].kind, ExprKind::Closure { .. })
                {
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                    let res = self.check_expr(expr, None);
                    self.expected_closure_sig = prev_csig;
                    return res;
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("into_iter")
                    && let Some(arg_hint) = self.infer_iter_expr_hint(&args[0], item_ty)
                {
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::PendingArgHint::Type(arg_hint));
                    let res = self.check_expr(expr, Some(arg_hint));
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
                if let ExprKind::Tuple(es) = &args[0].kind
                    && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                    && es.len() == ts.elems.len()
                {
                    let mut u_elems = Vec::with_capacity(es.len());
                    let mut any_inferred = false;
                    let mut all_ok = true;
                    for (e, &t) in es.iter().zip(ts.elems.iter()) {
                        if let Some(ih) = self.infer_iter_expr_hint(e, t) {
                            u_elems.push(ih);
                            any_inferred = true;
                        } else if let Some(qt) = self.quick_infer_expr_ty_ex(e, true) {
                            u_elems.push(qt);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok && any_inferred {
                        let prev_arg0 = self.pending_arg0_hint.take();
                        self.pending_arg0_hint = Some(super::PendingArgHint::Type(
                            self.sema.types.intern_tuple(u_elems),
                        ));
                        let res = self.check_expr(expr, None);
                        self.pending_arg0_hint = prev_arg0;
                        return res;
                    }
                }
            }
        }
        self.check_expr(expr, None)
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

        let skip_inherent_for_type_param = if let HirExprKind::Local(lid) = hrecv.kind {
            let vname = &self.locals[lid.0 as usize].name;
            self.type_param_vars.contains(vname)
                && self
                    .param_trait_bound_hints
                    .get(vname)
                    .is_some_and(|hints| {
                        hints.iter().any(|(btid, _)| {
                            self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                        })
                    })
        } else {
            false
        };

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
        if !skip_inherent_for_type_param
            && (ty_args.is_empty()
                || matches!(
                    method,
                    "parse"
                        | "cast"
                        | "as_chunks"
                        | "as_chunks_mut"
                        | "first_chunk"
                        | "last_chunk"
                        | "binary_search_by"
                        | "binary_search_by_key"
                        | "try_into"
                ))
            && let Some(res) = self.try_builtin_slice_or_array_method(
                slice_recv.clone(),
                method,
                ty_args,
                args,
                expected,
                span,
            )?
        {
            return Ok(res);
        }

        // Intercept `Vec::get(range)` / `Vec::get_mut(range)` before `Vec`'s inherent `usize` methods.
        if !skip_inherent_for_type_param
            && ty_args.is_empty()
            && args.len() == 1
            && matches!(
                method,
                "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
            )
        {
            let vec_base = if let TypeKind::Ref { inner, .. } =
                self.sema.types.get(slice_recv.ty).clone()
                && self.sema.vec_elem_ty(inner).is_some()
            {
                Some((
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(slice_recv.clone()),
                        },
                        ty: inner,
                        span: recv_span,
                    },
                    self.sema.vec_elem_ty(inner).unwrap(),
                ))
            } else {
                self.sema
                    .vec_elem_ty(slice_recv.ty)
                    .map(|elem| (slice_recv.clone(), elem))
            };
            if let Some((vb, elem)) = vec_base {
                let want_mut = matches!(method, "get_mut" | "get_unchecked_mut");
                let sl_expr = self.make_vec_slice_expr(vb, elem, want_mut, span);
                if let Some(ranged) = self.try_slice_range_get(
                    sl_expr,
                    elem,
                    &args[0],
                    want_mut,
                    matches!(method, "get_unchecked" | "get_unchecked_mut"),
                    span,
                )? {
                    return Ok(ranged);
                }
            }
        }

        // 2. Built-in methods on integers and floats.
        let stripped_recv = self.auto_deref_all(hrecv.clone());
        if !skip_inherent_for_type_param
            && (ty_args.is_empty() || method == "to_int_unchecked")
            && let Some(res) = self.try_builtin_primitive_method(
                &stripped_recv,
                method,
                ty_args,
                args,
                expected,
                span,
            )?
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
            let mut inh_targets = if skip_inherent_for_type_param {
                Vec::new()
            } else {
                vec![(target_self, false)]
            };
            if !skip_inherent_for_type_param
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(target_self).clone()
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

            // Arbitrary `self: Pin<&mut Self>` / `self: Pin<&Self>` inherent methods
            // (e.g. `pin-project-lite`'s `project` / `project_ref` / `project_replace`).
            if let TypeKind::Struct(pin_st) = self.sema.types.get(target_self).clone()
                && pin_st.name.starts_with("Pin<")
                && pin_st.fields.len() == 1
                && let Some(pin_inner) = self.sema.types.deref_inner(pin_st.fields[0].ty)
            {
                if ty_args.is_empty()
                    && let Some(&fid) = self
                        .sema
                        .inherent_methods
                        .get(&(pin_inner, String::from(method)))
                {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    if sig.params.len() == args.len() + 1 && sig.params[0] == target_self {
                        let mut hargs = Vec::with_capacity(args.len() + 1);
                        hargs.push(hrecv);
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
                    self.sema.find_generic_impl_method(pin_inner, method)
                    && matches!(
                        fdecl.params.first(),
                        Some(FnParam::Typed { pat: Pat { kind: PatKind::Ident { name, .. }, .. }, .. })
                            if name == "self"
                    )
                {
                    let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        imp_mod,
                        imp_file,
                        Some(pin_inner),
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
                if let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                    self.sema.find_generic_impl_method(dyn_ty, method)
                    && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                {
                    let impl_generics = self.sema.generic_impls[imp_idx].block.generics.clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx: imp_idx,
                            method_name: String::from(method),
                        },
                        fn_mod,
                        fn_file,
                        Some(dyn_ty),
                        &impl_generics,
                        Some(&imp_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((dyn_recv, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
                if let Some(res) =
                    self.try_emit_dyn_method_call(dyn_recv, dyn_ty, None, method, args, span)?
                {
                    return Ok(res);
                }
            }

            let prefer_ref_clone = method == "clone"
                && expected == Some(target_self)
                && matches!(
                    self.sema.types.get(target_self),
                    TypeKind::Ref { mutable: false, .. }
                );
            let mut trait_probes: Vec<(TypeId, Option<bool>)> = vec![(target_self, Some(false))];
            if prefer_ref_clone {
                trait_probes.push((target_self, Some(true)));
            }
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
                if recv_mut && self.sema.types.is_unsized(inner) {
                    let imm_ref = self.sema.types.intern_ref(false, inner);
                    trait_probes.push((imm_ref, Some(true)));
                }
                if let TypeKind::Array { elem, .. } = self.sema.types.get(inner).clone() {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(recv_mut, sl);
                    trait_probes.push((sl_ref, Some(false)));
                    trait_probes.push((sl_ref, Some(true)));
                    if recv_mut {
                        let imm_sl_ref = self.sema.types.intern_ref(false, sl);
                        trait_probes.push((imm_sl_ref, Some(false)));
                        trait_probes.push((imm_sl_ref, Some(true)));
                    }
                }
            }
            if !prefer_ref_clone {
                trait_probes.push((target_self, Some(true)));
            }
            if !matches!(self.sema.types.get(target_self), TypeKind::Ref { .. }) {
                let imm_ref = self.sema.types.intern_ref(false, target_self);
                let mut_ref = self.sema.types.intern_ref(true, target_self);
                trait_probes.push((imm_ref, Some(false)));
                trait_probes.push((mut_ref, Some(false)));
            }
            if let TypeKind::Ptr {
                mutable: true,
                inner,
            } = self.sema.types.get(target_self).clone()
            {
                let const_ptr = self.sema.types.intern_ptr(false, inner);
                trait_probes.push((const_ptr, Some(false)));
                trait_probes.push((const_ptr, Some(true)));
            }
            let param_bound_hints: Vec<(TraitId, Vec<TypeId>)> =
                if let HirExprKind::Local(lid) = hrecv.kind {
                    let direct = self
                        .param_trait_bound_hints
                        .get(&self.locals[lid.0 as usize].name)
                        .cloned()
                        .unwrap_or_default();
                    if !direct.is_empty() {
                        direct
                    } else {
                        self.ty_trait_bound_hints
                            .get(&target_self)
                            .cloned()
                            .unwrap_or_default()
                    }
                } else {
                    self.ty_trait_bound_hints
                        .get(&target_self)
                        .cloned()
                        .unwrap_or_default()
                };
            let deref_has_inherent_borrow =
                matches!(method, "borrow" | "borrow_mut") && args.is_empty() && {
                    let base_ty = self
                        .sema
                        .types
                        .deref_inner(target_self)
                        .unwrap_or(target_self);
                    let smart_inner = self
                        .sema
                        .box_inner_ty(base_ty)
                        .or_else(|| self.sema.rc_inner_ty(base_ty));
                    smart_inner.is_some_and(|si| {
                        self.sema
                            .inherent_methods
                            .contains_key(&(si, String::from(method)))
                            || self.sema.find_generic_impl_method(si, method).is_some()
                    })
                };
            for (tr_self, want_ref_opt) in trait_probes {
                let mut found_tr = None;
                for (btid, bargs) in &param_bound_hints {
                    if self.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(*btid),
                            bargs,
                            true,
                        );
                        if found_tr.is_some() {
                            break;
                        }
                    }
                }
                if found_tr.is_none()
                    && method == "extend"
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
                if found_tr.is_none() {
                    found_tr = self.find_trait_method_by_sig(tr_self, method, args, expected);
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
                    let is_ref_ret_trait =
                        matches!(method, "borrow" | "borrow_mut" | "as_ref" | "as_mut");
                    if is_ref_ret_trait && let Some(inner) = self.sema.types.deref_inner(exp_ty) {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[inner],
                            true,
                        );
                        // If `&T` doesn't implement `Borrow<U>` / `AsRef<U>` directly but
                        // auto-deref `T` does, skip `&T` so the deref chain reaches `T`.
                        if found_tr.is_none()
                            && let Some(derefed_self) = self.sema.types.deref_inner(tr_self)
                            && self
                                .sema
                                .find_trait_impl_method_ex(
                                    derefed_self,
                                    method,
                                    None,
                                    &[inner],
                                    true,
                                )
                                .is_some()
                        {
                            continue;
                        }
                    }
                    if found_tr.is_none() {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[exp_ty],
                            true,
                        );
                    }
                    if found_tr.is_none()
                        && !is_ref_ret_trait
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
                    if found_tr.is_none()
                        && method == "try_into"
                        && args.is_empty()
                        && let Some(ti_tid) = self.sema.core_trait_id("convert", "TryInto")
                        && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                        && let Some(ok_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ti_tid),
                            &[ok_v.fields[0].ty],
                            true,
                        );
                    }
                    if found_tr.is_none()
                        && let Some((bgid, bmargs)) =
                            self.sema.mono_type_origin.get(&exp_ty).cloned()
                        && self.sema.generic_types[bgid.0 as usize].name == "Bound"
                        && bmargs.len() == 1
                        && let MonoArg::Type(b_inner) = bmargs[0]
                    {
                        let elem = self.sema.types.deref_inner(b_inner).unwrap_or(b_inner);
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[elem],
                            true,
                        );
                    }
                }
                if found_tr.is_none() {
                    // Prefer non-generic traits explicitly in scope in the current module/block
                    // over foreign traits (e.g. `use crate::util::primitives::IteratorIndexExt`).
                    let mut local_tids: Vec<TraitId> = Vec::new();
                    for &tid in self.sema.modules[self.mod_id].traits.values() {
                        let tr = &self.sema.traits[tid.0 as usize];
                        if tr.decl.generics.is_empty()
                            && tr
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                            && !local_tids.contains(&tid)
                        {
                            local_tids.push(tid);
                        }
                    }
                    let mut matches_found = Vec::new();
                    for tid in local_tids {
                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(tid),
                            &[],
                            true,
                        ) {
                            matches_found.push(m);
                        }
                    }
                    if matches_found.len() == 1 {
                        found_tr = matches_found.into_iter().next();
                    } else if matches_found.len() > 1 {
                        if let Some(exp_ty) = expected {
                            for m in &matches_found {
                                let (_, ref imp_subst, ref fdecl, _, fn_mod, _) = *m;
                                if fdecl.generics.is_empty()
                                    && let Some(ref ret_te) = fdecl.ret
                                    && self.try_resolve_under(
                                        ret_te,
                                        fn_mod,
                                        Some(tr_self),
                                        Some(imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) == Some(exp_ty)
                                {
                                    found_tr = Some(m.clone());
                                    break;
                                }
                            }
                        }
                        if found_tr.is_none() {
                            // Prefer concrete / non-blanket trait impl over blanket impl.
                            found_tr = matches_found
                                .iter()
                                .find(|(imp_idx, _, _, _, _, _)| {
                                    let imp = &self.sema.trait_impls[*imp_idx];
                                    imp.resolved_target.is_some()
                                        || !matches!(
                                            &imp.block.target.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1 && args.is_empty()
                                        )
                                })
                                .cloned()
                                .or_else(|| matches_found.into_iter().next());
                        }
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
                    if deref_has_inherent_borrow
                        && self.sema.trait_impls[impl_idx].trait_id.is_some_and(|tid| {
                            Some(tid) == self.sema.core_trait_id("borrow", "Borrow")
                                || Some(tid) == self.sema.core_trait_id("borrow", "BorrowMut")
                        })
                    {
                        continue;
                    }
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
                    let eff_hrecv = if tr_self != target_self {
                        match self.sema.types.get(tr_self).clone() {
                            TypeKind::Ref { mutable, inner }
                                if !*is_ref && inner == target_self =>
                            {
                                HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: if mutable {
                                            UnaryOp::AddrOfMut
                                        } else {
                                            UnaryOp::AddrOf
                                        },
                                        expr: Box::new(hrecv),
                                    },
                                    ty: tr_self,
                                    span: recv_span,
                                }
                            }
                            TypeKind::Ptr { mutable: false, .. }
                                if matches!(
                                    self.sema.types.get(target_self),
                                    TypeKind::Ptr { mutable: true, .. }
                                ) =>
                            {
                                HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(hrecv),
                                    },
                                    ty: tr_self,
                                    span: recv_span,
                                }
                            }
                            TypeKind::Ref {
                                mutable: false,
                                inner: tr_inner,
                            } if matches!(
                                self.sema.types.get(target_self),
                                TypeKind::Ref {
                                    mutable: true,
                                    inner: tgt_inner,
                                } if *tgt_inner == tr_inner
                            ) =>
                            {
                                HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(hrecv),
                                    },
                                    ty: tr_self,
                                    span: recv_span,
                                }
                            }
                            TypeKind::Ref {
                                inner: tr_inner, ..
                            } if matches!(self.sema.types.get(tr_inner), TypeKind::Slice(_))
                                && matches!(
                                    self.sema.types.get(target_self),
                                    TypeKind::Ref { inner: tgt_inner, .. }
                                        if matches!(
                                            self.sema.types.get(*tgt_inner),
                                            TypeKind::Array { .. }
                                        )
                                ) =>
                            {
                                self.coerce_expr(hrecv.clone(), tr_self).unwrap_or(hrecv)
                            }
                            _ => hrecv,
                        }
                    } else {
                        hrecv
                    };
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
                        Some((eff_hrecv, recv_span)),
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
            let mut is_mut_ref = self.hir_place_is_mutable(&base_recv);
            while let TypeKind::Ref { mutable, inner } = self.sema.types.get(base_recv.ty).clone() {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                is_mut_ref &= mutable;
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
            let want_mut_deref =
                if is_mut_ref && let Some(deref_target) = self.peek_deref_target_ty(base_recv.ty) {
                    self.method_needs_mut_self(deref_target, method)
                } else {
                    false
                };
            if let Some((dref_call, target_ty)) =
                self.try_call_deref_trait(base_recv, want_mut_deref, recv_span)?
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
                return Ok(self.materialize_copy_clone(stripped_recv, span));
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
        required_trait: Option<TraitId>,
        method: &str,
        args: &[Expr],
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let TypeKind::DynTrait(dt) = self.sema.types.get(dyn_ty).clone() else {
            return Ok(None);
        };
        let slots = self.sema.dyn_vtable_slots(dyn_ty);
        let Some((slot_idx, (_, _, decl_opt))) =
            slots.into_iter().enumerate().find(|(_, (st, mname, _))| {
                mname == method && required_trait.is_none_or(|rt| *st == Some(rt))
            })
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

    pub(super) fn materialize_copy_clone(&mut self, expr: HirExpr, span: Span) -> HirExpr {
        let ty = expr.ty;
        let tmp = self.alloc_local(String::from("__clone_tmp"), ty, true, false, span);
        HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: tmp,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        },
                        init: Some(expr),
                        span,
                    }],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty,
                        span,
                    })),
                    ty,
                    span,
                },
            },
            ty,
            span,
        }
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_untyped_int_from_trait_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        // Hint untyped range endpoints from `R: RangeBounds<usize>` (e.g. `v.extend_from_within(0..)`).
        if let ExprKind::Range {
            start,
            end,
            inclusive,
        } = &arg.kind
            && (start.as_deref().is_some_and(is_untyped_int_expr)
                || end.as_deref().is_some_and(is_untyped_int_expr))
            && let TypeExprKind::Path { segs, args } = &pte.kind
            && segs.len() == 1
            && args.is_empty()
        {
            let rname_opt = match (start.is_some(), end.is_some(), *inclusive) {
                (true, true, false) => Some("Range"),
                (true, true, true) => Some("RangeInclusive"),
                (true, false, false) => Some("RangeFrom"),
                (false, true, false) => Some("RangeTo"),
                (false, true, true) => Some("RangeToInclusive"),
                _ => None,
            };
            let rb_ty = generics.iter().find_map(|gp| {
                if let GenericParam::Type {
                    name,
                    trait_bound_args,
                    ..
                } = gp
                    && name == &segs[0]
                {
                    trait_bound_args.iter().find_map(|(tpath, targs)| {
                        if tpath.last().map(String::as_str) == Some("RangeBounds")
                            && let Some(GenericArg::Type(target_te)) = targs.first()
                        {
                            self.try_resolve_under(
                                target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                            .filter(|&t| self.sema.types.is_int(t))
                        } else {
                            None
                        }
                    })
                } else {
                    None
                }
            });
            if let (Some(rn), Some(elem_t)) = (rname_opt, rb_ty)
                && let Some(cm) = self.sema.core_mod_id
                && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rn)
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(elem_t)],
                    arg.span,
                )
            {
                return Some(rty);
            }
        }
        // Peel matching `[..]` array wrapper (e.g. `[&0, &1]` vs `[&Q; N]`).
        let (arr_len, elem_arg, elem_pte) = match (&arg.kind, &pte.kind) {
            (ExprKind::Array(es), TypeExprKind::Array(ep, _)) if !es.is_empty() => {
                let all_untyped = es.iter().all(|e| match (&e.kind, &ep.kind) {
                    (
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: ia,
                        },
                        TypeExprKind::Ref { .. },
                    ) => is_untyped_int_expr(ia),
                    _ => is_untyped_int_expr(e),
                });
                if !all_untyped {
                    return None;
                }
                (Some(es.len() as u64), &es[0], ep.as_ref())
            }
            _ => (None, arg, pte),
        };
        let (is_ref, is_mut, inner_arg, inner_pte) = match (&elem_arg.kind, &elem_pte.kind) {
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
            _ => (false, false, elem_arg, elem_pte),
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
        let mut inner_ty: Option<TypeId> = None;
        for gp in generics {
            if let GenericParam::Type {
                name,
                trait_bound_args,
                ..
            } = gp
                && name == pname
            {
                for (tpath, targs) in trait_bound_args {
                    if let Some(last) = tpath.last().map(String::as_str)
                        && matches!(
                            last,
                            "Equivalent"
                                | "Comparable"
                                | "Borrow"
                                | "SampleBorrow"
                                | "PartialEq"
                                | "PartialOrd"
                        )
                        && let Some(GenericArg::Type(target_te)) = targs.first()
                        && let Some(target_ty) = self.try_resolve_under(
                            target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && self.sema.types.is_int(target_ty)
                    {
                        inner_ty = Some(target_ty);
                        break;
                    }
                }
            }
        }
        if inner_ty.is_none() {
            for (target_te, tpath, targs) in where_trait_bounds {
                if let Some(last) = tpath.last().map(String::as_str)
                    && matches!(
                        last,
                        "Borrow" | "Equivalent" | "Comparable" | "SampleBorrow"
                    )
                    && let Some(GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args },
                        ..
                    })) = targs.first()
                    && segs.len() == 1
                    && args.is_empty()
                    && &segs[0] == pname
                    && let Some(target_ty) = self.try_resolve_under(
                        target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    )
                    && self.sema.types.is_int(target_ty)
                {
                    inner_ty = Some(target_ty);
                    break;
                }
            }
        }
        if inner_ty.is_none() {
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
            inner_ty = found;
        }
        let mut res = inner_ty?;
        if is_ref {
            res = self.sema.types.intern_ref(is_mut, res);
        }
        if let Some(n) = arr_len {
            res = self.sema.types.intern_array(res, n);
        }
        Some(res)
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
                assoc_bounds,
                ..
            } = gp
            else {
                continue;
            };
            let Some(&bound_ty) = inf_types.get(name) else {
                continue;
            };
            for (tpath, assoc_name, assoc_te) in assoc_bounds {
                let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                if let Some(actual) = self.sema.resolve_assoc_type(bound_ty, req_tid, assoc_name) {
                    self.sema.unify_type_expr(
                        assoc_te, actual, generics, inf_types, inf_consts, tpl_mod, None,
                    );
                }
            }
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
                let mut cand_tys = vec![bound_ty];
                if let Some(inner) = self.sema.types.deref_inner(bound_ty) {
                    cand_tys.push(inner);
                }
                'cand: for cand_ty in cand_tys {
                    for idx in 0..n {
                        let imp_ref = &self.sema.trait_impls[idx];
                        if imp_ref.trait_id != Some(tid) {
                            continue;
                        }
                        let Some((_, ref imp_targs)) = imp_ref.block.trait_path else {
                            continue;
                        };
                        if imp_targs.len() != bargs.len() {
                            continue;
                        }
                        let imp_gens = imp_ref.block.generics.clone();
                        let imp_target = imp_ref.block.target.clone();
                        let imp_targs = imp_targs.clone();
                        let imp_mod = imp_ref.mod_id;
                        let Some(subst) =
                            self.sema
                                .match_impl_target(&imp_gens, &imp_target, cand_ty, imp_mod)
                        else {
                            continue;
                        };
                        self.sema.push_subst(subst);
                        let mut resolved_imp_args = Vec::with_capacity(imp_targs.len());
                        for ia in &imp_targs {
                            if let GenericArg::Type(ite) = ia {
                                resolved_imp_args
                                    .push(self.sema.resolve_type(ite, imp_mod, Some(cand_ty)).ok());
                            } else {
                                resolved_imp_args.push(None);
                            }
                        }
                        self.sema.pop_subst();
                        if resolved_imp_args.iter().any(Option::is_some) {
                            for (ba, ria) in bargs.iter().zip(resolved_imp_args.iter()) {
                                if let (GenericArg::Type(bte), Some(ct)) = (ba, *ria) {
                                    self.sema.unify_type_expr(
                                        bte, ct, generics, inf_types, inf_consts, tpl_mod, None,
                                    );
                                }
                            }
                            break 'cand;
                        }
                    }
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

    fn find_trait_method_by_sig(
        &mut self,
        self_ty: TypeId,
        method: &str,
        args: &[Expr],
        expected: Option<TypeId>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        let arg_tys: Vec<Option<TypeId>> =
            args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
        if arg_tys.iter().all(Option::is_none) && expected.is_none() {
            return None;
        }
        let n = self.sema.trait_impls.len();
        for idx in 0..n {
            let imp_ref = &self.sema.trait_impls[idx];
            let Some((_, ref imp_targs)) = imp_ref.block.trait_path else {
                continue;
            };
            if imp_targs.is_empty() || imp_ref.block.generics.is_empty() {
                continue;
            }
            let Some(tid) = imp_ref.trait_id else {
                continue;
            };
            let has_method = imp_ref.block.items.iter().any(
                |it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method && f.body.is_some()),
            ) || self.sema.traits[tid.0 as usize]
                .decl
                .items
                .iter()
                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method && f.body.is_some()));
            if !has_method {
                continue;
            }
            let imp = self.sema.trait_impls[idx].clone();
            let Some((fdecl, _, fn_mod, _)) =
                self.sema.lookup_trait_impl_or_default_method(&imp, method)
            else {
                continue;
            };
            if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
                continue;
            }
            if fdecl.params.len() != args.len() + 1 {
                continue;
            }
            let mut all_gens = imp.block.generics.clone();
            for gp in &fdecl.generics {
                let gname = match gp {
                    GenericParam::Type { name, .. } | GenericParam::Const { name, .. } => name,
                };
                if !all_gens.iter().any(|eg| match eg {
                    GenericParam::Type { name, .. } | GenericParam::Const { name, .. } => {
                        name == gname
                    }
                }) {
                    all_gens.push(gp.clone());
                }
            }
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            self.sema.unify_type_expr(
                &imp.block.target,
                self_ty,
                &all_gens,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
                Some(self_ty),
            );
            for (p, aty_opt) in fdecl.params.iter().skip(1).zip(arg_tys.iter()) {
                if let (FnParam::Typed { ty: pte, .. }, Some(aty)) = (p, *aty_opt) {
                    self.sema.unify_type_expr(
                        pte,
                        aty,
                        &all_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        fn_mod,
                        Some(self_ty),
                    );
                }
            }
            if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected) {
                self.sema.unify_type_expr(
                    ret_te,
                    exp,
                    &all_gens,
                    &mut inf_types,
                    &mut inf_consts,
                    fn_mod,
                    Some(self_ty),
                );
            }
            self.propagate_trait_bound_args(&all_gens, &mut inf_types, &mut inf_consts, fn_mod);
            let mut params_match = true;
            for (p, aty_opt) in fdecl.params.iter().skip(1).zip(arg_tys.iter()) {
                if let (FnParam::Typed { ty: pte, .. }, Some(aty)) = (p, *aty_opt)
                    && let Some(rpty) = self.try_resolve_under(
                        pte,
                        fn_mod,
                        Some(self_ty),
                        None,
                        &inf_types,
                        &inf_consts,
                    )
                    && rpty != aty
                {
                    let ref_compat = match (self.sema.types.get(rpty), self.sema.types.get(aty)) {
                        (
                            TypeKind::Ref {
                                mutable: pm,
                                inner: pi,
                            },
                            TypeKind::Ref {
                                mutable: am,
                                inner: ai,
                            },
                        ) => {
                            (!*pm || *am)
                                && (*pi == *ai
                                    || matches!(
                                        (self.sema.types.get(*pi), self.sema.types.get(*ai)),
                                        (TypeKind::Slice(pe), TypeKind::Array { elem: ae, .. })
                                            if pe == ae
                                    ))
                        }
                        _ => false,
                    };
                    if !ref_compat {
                        params_match = false;
                        break;
                    }
                }
            }
            if !params_match {
                continue;
            }
            if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected)
                && let Some(rrty) = self.try_resolve_under(
                    ret_te,
                    fn_mod,
                    Some(self_ty),
                    None,
                    &inf_types,
                    &inf_consts,
                )
                && rrty != exp
            {
                continue;
            }
            let mut trait_arg_tys = Vec::new();
            let mut ok = true;
            if let Some((_, ref targs)) = imp.block.trait_path {
                for ga in targs {
                    if let GenericArg::Type(te) = ga {
                        if let Some(t) = self.try_resolve_under(
                            te,
                            imp.mod_id,
                            Some(self_ty),
                            None,
                            &inf_types,
                            &inf_consts,
                        ) {
                            trait_arg_tys.push(t);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                }
            }
            if !ok || trait_arg_tys.is_empty() {
                continue;
            }
            if let Some(found) = self.sema.find_trait_impl_method_ex(
                self_ty,
                method,
                Some(tid),
                &trait_arg_tys,
                true,
            ) {
                return Some(found);
            }
        }
        None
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
