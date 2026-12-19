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

    pub(super) fn peek_deref_target_ty(&mut self, ty: TypeId) -> Option<TypeId> {
        let target_ty = match self.sema.types.get(ty).clone() {
            TypeKind::Ref { inner, .. }
                if self.sema.types.is_unsized(inner)
                    && !matches!(
                        self.sema.types.get(inner),
                        TypeKind::Str | TypeKind::Slice(_)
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
            if let Some(fid) = self.sema.get_inherent_method(cur, method) {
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
        if is_bare_none_path(expr) {
            return true;
        }
        if let ExprKind::Block { block, .. } = &expr.kind
            && block.stmts.is_empty()
            && let Some(t) = block.tail.as_deref()
        {
            return self.receiver_is_option_like(t);
        }
        if let ExprKind::Try(inner) = &expr.kind {
            let mut peeled = inner.as_ref();
            while let ExprKind::MethodCall {
                receiver, method, ..
            } = &peeled.kind
                && matches!(
                    method.as_str(),
                    "context" | "with_context" | "map_err" | "or_raise" | "or_error"
                )
            {
                peeled = receiver;
            }
            if let ExprKind::MethodCall {
                receiver: tr_recv,
                method,
                args,
                ..
            } = &peeled.kind
                && args.is_empty()
            {
                if method == "optional" {
                    return true;
                }
                if method == "transpose" && self.receiver_is_option_like(tr_recv) {
                    return true;
                }
            }
            if let ExprKind::MethodCall {
                receiver: m_recv,
                method: m_name,
                ..
            } = &peeled.kind
                && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
            {
                let base_rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                if let Some((_, _, fdecl, _, fn_mod, _)) = self
                    .sema
                    .find_generic_impl_method(base_rty, m_name)
                    .or_else(|| self.sema.find_trait_impl_method(base_rty, m_name, None))
                    && let Some(ret_te) = &fdecl.ret
                {
                    let (umod, exp_rt) = self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                    if let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &exp_rt.kind
                        && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, umod)
                        && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_result_gid()
                        && let Some(GenericArg::Type(ok_te)) = rargs.first()
                        && let TypeExprKind::Path { segs: osegs, .. } = &ok_te.kind
                        && let Some(ogid) = self.sema.resolve_generic_type_path(osegs, umod)
                        && Some(self.unwrap_generic_type_alias(ogid)) == self.sema.core_option_gid()
                    {
                        return true;
                    }
                }
            }
            if let ExprKind::Call { callee, .. } = &inner.kind
                && let ExprKind::Path { segs, .. } = &callee.kind
                && segs.len() >= 2
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                    self.unwrap_generic_type_alias(gid),
                    segs.last().unwrap(),
                )
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, imp.mod_id)
                && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_result_gid()
                && let Some(GenericArg::Type(ok_te)) = rargs.first()
                && let TypeExprKind::Path { segs: osegs, .. } = &ok_te.kind
                && let Some(ogid) = self.sema.resolve_generic_type_path(osegs, imp.mod_id)
                && Some(self.unwrap_generic_type_alias(ogid)) == self.sema.core_option_gid()
            {
                return true;
            }
        }
        if let Some(ty) = self.quick_infer_expr_ty(expr) {
            let base = self.sema.types.deref_inner(ty).unwrap_or(ty);
            if let Some((gid, _)) = self.sema.mono_type_origin.get(&base)
                && Some(*gid) == self.sema.core_option_gid()
            {
                return true;
            }
        }
        if let ExprKind::Call { callee, .. } = &expr.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
        {
            let tpl = &self.sema.generic_fns[gfid.0 as usize];
            if let Some(ret_te) = &tpl.decl.ret
                && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, tpl.mod_id)
                && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_option_gid()
            {
                return true;
            }
        }
        if let ExprKind::Call { callee, .. } = &expr.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.len() >= 2
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                self.unwrap_generic_type_alias(gid),
                segs.last().unwrap(),
            )
            && let Some(ret_te) = &fdecl.ret
            && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
            && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, imp.mod_id)
            && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_option_gid()
        {
            return true;
        }
        if let ExprKind::Call { callee, .. } = &expr.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.len() >= 2
            && let Some(tid) = self
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let mname = segs.last().unwrap();
            let tr = &self.sema.traits[tid.0 as usize];
            if let Some(TraitItem::Fn(fdecl)) = tr
                .decl
                .items
                .iter()
                .find(|it| matches!(it, TraitItem::Fn(f) if f.name == *mname))
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, tr.mod_id)
                && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_option_gid()
            {
                return true;
            }
        }
        if let ExprKind::Call { callee, .. } = &expr.kind
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.len() >= 2
            && segs[segs.len() - 2] == "Option"
        {
            return true;
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            args,
            ..
        } = &expr.kind
        {
            if method == "pipe"
                && args.len() == 1
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &args[0].kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
            {
                let ret_te_mod: Option<(TypeExpr, usize)> = if let Some(gfid) =
                    self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let tpl = &self.sema.generic_fns[gfid.0 as usize];
                    tpl.decl.ret.clone().map(|rt| (rt, tpl.mod_id))
                } else if segs.len() >= 2
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                        self.unwrap_generic_type_alias(raw_gid),
                        segs.last().unwrap(),
                    )
                {
                    fdecl.ret.clone().map(|rt| (rt, imp.mod_id))
                } else {
                    None
                };
                if let Some((ret_te, rmod)) = ret_te_mod
                    && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                    && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, rmod)
                    && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_option_gid()
                {
                    return true;
                }
            }
            if matches!(method.as_str(), "parse" | "try_into" | "try_from") {
                return false;
            }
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
                    | "trim_prefix"
                    | "trim_suffix"
                    | "checked_add"
                    | "checked_sub"
                    | "checked_mul"
                    | "checked_div"
                    | "checked_div_euclid"
                    | "checked_rem_euclid"
                    | "downcast_ref"
                    | "downcast_mut"
                    | "as_array"
                    | "as_array_mut"
                    | "as_mut_array"
                    | "first_chunk"
                    | "last_chunk"
                    | "first_chunk_mut"
                    | "last_chunk_mut"
                    | "split_first_chunk"
                    | "split_first_chunk_mut"
                    | "split_last_chunk"
                    | "split_last_chunk_mut"
            ) {
                return true;
            }
            if let Some(rty) = self.quick_infer_expr_ty(receiver) {
                let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
                if let Some((_, _, fdecl, _, fn_mod, _)) = self
                    .sema
                    .find_generic_impl_method(base_rty, method)
                    .or_else(|| self.sema.find_trait_impl_method(base_rty, method, None))
                    && let Some(ret_te) = &fdecl.ret
                    && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                    && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, fn_mod)
                    && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_option_gid()
                {
                    return true;
                }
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
            if let Some(rty_raw) = self.quick_infer_expr_ty(receiver) {
                let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                let mut fdecl_opt = self
                    .sema
                    .find_generic_impl_method(rty, method)
                    .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                    .map(|(_, _, fd, _, fm, _)| (fd, fm));
                if fdecl_opt.is_none()
                    && let TypeKind::Array { elem, .. } = *self.sema.types.get(rty)
                {
                    let sl = self.sema.types.intern_slice(elem);
                    fdecl_opt = self
                        .sema
                        .find_trait_impl_method(sl, method, None)
                        .map(|(_, _, fd, _, fm, _)| (fd, fm));
                }
                if fdecl_opt.is_none()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    && let Some(dt) = self.sema.resolve_assoc_type(rty, Some(deref_tid), "Target")
                {
                    fdecl_opt = self
                        .sema
                        .find_generic_impl_method(dt, method)
                        .or_else(|| self.sema.find_trait_impl_method(dt, method, None))
                        .map(|(_, _, fd, _, fm, _)| (fd, fm));
                    if fdecl_opt.is_none()
                        && let TypeKind::Array { elem, .. } = *self.sema.types.get(dt)
                    {
                        let sl = self.sema.types.intern_slice(elem);
                        fdecl_opt = self
                            .sema
                            .find_trait_impl_method(sl, method, None)
                            .map(|(_, _, fd, _, fm, _)| (fd, fm));
                    }
                }
                if let Some((fdecl, fm)) = fdecl_opt
                    && let Some(ret_te) = &fdecl.ret
                    && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                    && let Some(rgid) = self.sema.resolve_generic_type_path(rsegs, fm)
                    && Some(self.unwrap_generic_type_alias(rgid)) == self.sema.core_option_gid()
                {
                    return true;
                }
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
                let addr = self.make_ref_expr(hrecv, want_mut, ref_ty, recv_span);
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
        // Track if a deferred container (`Vec::new()` / `FuturesUnordered::new()`) is used
        // before its first `.push(...)` call (e.g. `futs.next()` before `futs.push(async move {})`),
        // so the enclosing block re-checks statements once the real element type is discovered.
        if method != "push" {
            let mut r_base = receiver;
            while let ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } = &r_base.kind
            {
                r_base = expr;
            }
            if let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: pta,
            } = &r_base.kind
                && segs.len() == 1
                && parent_ty_args.is_empty()
                && pta.is_empty()
                && let Some((lid, _)) = self.lookup_local(&segs[0])
                && let Some(d) = self.deferred_empty_vecs.get_mut(&lid)
                && d.resolved_ty.is_none()
            {
                d.used_before_push = true;
            }
        }
        // Resolve deferred `let mut v = Vec::new();` / `FuturesUnordered::new()` on its first
        // `v.push(val)` call, enabling anonymous `async move` / closure element types.
        if method == "push"
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: pta,
            } = &receiver.kind
            && segs.len() == 1
            && parent_ty_args.is_empty()
            && pta.is_empty()
            && let Some((lid, _)) = self.lookup_local(&segs[0])
            && let Some((cgid, dev_prok, dev_arr_len)) = self
                .deferred_empty_vecs
                .get(&lid)
                .filter(|d| d.resolved_ty.is_none())
                .map(|d| (d.container_gid, d.provisional_result_ok, d.array_len))
        {
            let saved_prok = self.provisional_result_ok;
            if dev_prok.is_some() {
                self.provisional_result_ok = dev_prok;
            }
            let hval_res = self.check_expr(&args[0], None);
            self.provisional_result_ok = saved_prok;
            let hval = hval_res?;
            let elem_ty = hval.ty;
            if !self.sema.types.is_unsized(elem_ty) && elem_ty != TY_NEVER {
                let container_arg = if let Some(alen) = dev_arr_len {
                    self.sema.types.intern_array(elem_ty, alen)
                } else {
                    elem_ty
                };
                let real_vec_ty = self.sema.instantiate_generic_type_mono(
                    cgid,
                    vec![MonoArg::Type(container_arg)],
                    span,
                )?;
                let init_ast = self.deferred_empty_vecs[&lid].init_expr.clone();
                let real_init = self.check_expr(&init_ast, Some(real_vec_ty))?;
                self.locals[lid.0 as usize].ty = real_vec_ty;
                if let Some(d) = self.deferred_empty_vecs.get_mut(&lid) {
                    d.resolved_ty = Some(real_vec_ty);
                    d.resolved_init = Some(real_init);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(real_vec_ty, "push")
                {
                    let margs = self
                        .sema
                        .mono_type_origin
                        .get(&real_vec_ty)
                        .map(|(_, a)| a.clone())
                        .unwrap_or_else(|| vec![MonoArg::Type(elem_ty)]);
                    let fid = self.sema.instantiate_mono_fn(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: String::from("push"),
                        },
                        margs,
                        imp_mod,
                        imp_file,
                        Some(real_vec_ty),
                        &fdecl,
                        &fattrs,
                        impl_subst,
                        span,
                    )?;
                    let want_mut = matches!(
                        fdecl.params.first(),
                        Some(FnParam::SelfParam { is_mut: true, .. })
                    );
                    let hrecv_ref = HirExpr {
                        kind: HirExprKind::Unary {
                            op: if want_mut {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Local(lid),
                                ty: real_vec_ty,
                                span: receiver.span,
                            }),
                        },
                        ty: self.sema.types.intern_ref(want_mut, real_vec_ty),
                        span: receiver.span,
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::CallDirect {
                            callee: fid,
                            args: vec![hrecv_ref, hval],
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
            }
        }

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
                | "as_mut_bytes"
                | "reverse"
                | "swap"
                | "copy_from_slice"
                | "clone_from_slice"
                | "as_chunks_mut"
                | "as_rchunks_mut"
                | "as_flattened_mut"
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
                | "select_nth_unstable"
                | "select_nth_unstable_by"
                | "select_nth_unstable_by_key"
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
                | "get_disjoint_mut"
                | "chunk_by_mut"
                | "split_mut"
                | "chunks_mut"
                | "chunks_exact_mut"
                | "rchunks_mut"
                | "rchunks_exact_mut"
                | "write_byte"
                | "write_copy_of_slice"
                | "write_clone_of_slice"
                | "assume_init_drop"
                | "make_ascii_lowercase"
                | "make_ascii_uppercase"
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

        // Tuple `.race()` (e.g. `(self.recv.next(), poll_fn(|cx| { ...; Poll::Pending })).race()`):
        // check concrete futures first to learn their shared `Future::Output`, then pass
        // `dyn Future<Output = T>` into `poll_fn` / `pending` / unbound-generic sibling elements.
        if method == "race"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Tuple(es) = &receiver.kind
            && es.len() >= 2
        {
            let is_deferred_map = |this: &mut Self, e: &Expr| {
                let ExprKind::MethodCall {
                    method: m,
                    args: ma,
                    ..
                } = &e.kind
                else {
                    return false;
                };
                if m != "map" || ma.len() != 1 {
                    return false;
                }
                match &ma[0].kind {
                    ExprKind::Closure { body, .. } => {
                        expr_needs_inference_hint(body)
                            || is_bare_none_path(body)
                            || this.expr_has_unbound_generic_ret(body)
                    }
                    ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } if parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && let Some((gid, v_idx)) = this
                            .sema
                            .resolve_generic_enum_variant_path(segs, this.mod_id) =>
                    {
                        let tpl = &this.sema.generic_types[gid.0 as usize];
                        let GenericTypeKind::Enum(ed) = &tpl.kind else {
                            return false;
                        };
                        let field_tes: Vec<&TypeExpr> = match &ed.variants[v_idx].kind {
                            StructKind::Unit => Vec::new(),
                            StructKind::Tuple(tfs) => tfs.iter().map(|f| &f.ty).collect(),
                            StructKind::Named(nfs) => nfs.iter().map(|f| &f.ty).collect(),
                        };
                        fn te_mentions_param(te: &TypeExpr, param: &str) -> bool {
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    (segs.len() == 1 && args.is_empty() && segs[0] == param)
                                        || args.iter().any(|ga| match ga {
                                            GenericArg::Type(t) => te_mentions_param(t, param),
                                            _ => false,
                                        })
                                }
                                TypeExprKind::Ref { inner, .. }
                                | TypeExprKind::Ptr { inner, .. }
                                | TypeExprKind::Slice(inner)
                                | TypeExprKind::Array(inner, _) => te_mentions_param(inner, param),
                                TypeExprKind::Tuple(es) => {
                                    es.iter().any(|t| te_mentions_param(t, param))
                                }
                                TypeExprKind::Qualified { self_ty, .. } => {
                                    te_mentions_param(self_ty, param)
                                }
                                _ => false,
                            }
                        }
                        tpl.generics.iter().any(|gp| {
                            matches!(
                                gp,
                                GenericParam::Type { name, default: None, .. }
                                    if !field_tes.iter().any(|fte| te_mentions_param(fte, name))
                            )
                        })
                    }
                    _ => false,
                }
            };
            let is_deferred = |this: &mut Self, e: &Expr| {
                let is_map_call = matches!(
                    &e.kind,
                    ExprKind::MethodCall { method: m, args: ma, .. } if m == "map" && ma.len() == 1
                );
                is_deferred_map(this, e)
                    || (!is_map_call && this.expr_has_unbound_generic_ret(e))
                    || matches!(
                        &e.kind,
                        ExprKind::Call { callee, .. }
                            if matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("poll_fn" | "pending"))
                            )
                    )
            };
            let deferred_flags: Vec<bool> = es.iter().map(|e| is_deferred(self, e)).collect();
            if deferred_flags.iter().any(|&d| d) && deferred_flags.iter().any(|&d| !d) {
                let mut h_elems: Vec<Option<HirExpr>> = vec![None; es.len()];
                let mut elem_tys: Vec<TypeId> = vec![TY_UNIT; es.len()];
                let mut shared_out: Option<TypeId> = None;
                let fut_tid = self.sema.core_future_trait_id();
                for (i, e) in es.iter().enumerate() {
                    if !deferred_flags[i] {
                        let he = self.check_expr(e, None)?;
                        if shared_out.is_none()
                            && let Some(ft) = fut_tid
                        {
                            shared_out = self
                                .sema
                                .resolve_assoc_type(he.ty, Some(ft), "Output")
                                .or_else(|| {
                                    let (mgid, margs) = self.sema.mono_type_origin.get(&he.ty)?;
                                    if self.sema.generic_types[mgid.0 as usize].name == "Map"
                                        && let Some(&MonoArg::Type(fn_ty)) = margs.get(1)
                                    {
                                        if let Some(ci) = self.sema.closures.get(&fn_ty) {
                                            return Some(ci.ret);
                                        }
                                        if let TypeKind::FnPtr(fp) = self.sema.types.get(fn_ty) {
                                            return Some(fp.ret);
                                        }
                                    }
                                    None
                                });
                        }
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let fut_hint = shared_out.and_then(|out_ty| {
                    let ft = fut_tid?;
                    Some(self.sema.types.intern_dyn_trait(DynTraitType {
                        trait_id: ft.0 as usize,
                        name: String::from("Future"),
                        type_args: Vec::new(),
                        assoc_bindings: vec![(String::from("Output"), out_ty)],
                        fn_sig: None,
                    }))
                });
                for (i, e) in es.iter().enumerate() {
                    if deferred_flags[i] {
                        let he = if is_deferred_map(self, e)
                            && let Some(out_ty) = shared_out
                            && let ExprKind::MethodCall {
                                receiver: mr,
                                method: mm,
                                ty_args: mta,
                                args: margs,
                            } = &e.kind
                        {
                            let hmr = self.check_expr(mr, None)?;
                            let prev_csig = self.expected_closure_sig.take();
                            self.expected_closure_sig = Some((Vec::new(), Some(out_ty)));
                            let res = self.check_method_call_on_hir(
                                hmr, mr.span, mm, mta, margs, None, e.span, 0,
                            );
                            self.expected_closure_sig = prev_csig;
                            res?
                        } else {
                            self.check_expr(e, fut_hint)?
                        };
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let tup_ty = self.sema.types.intern_tuple(elem_tys);
                let hrecv = HirExpr {
                    kind: HirExprKind::TupleInit(h_elems.into_iter().map(Option::unwrap).collect()),
                    ty: tup_ty,
                    span: receiver.span,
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
            } else if es.len() == 2
                && deferred_flags.iter().all(|&d| d)
                && let Some(ft) = self.sema.core_future_trait_id()
                && let (
                    ExprKind::MethodCall {
                        receiver: r0,
                        method: m0,
                        ty_args: ta0,
                        args: a0,
                    },
                    ExprKind::MethodCall {
                        receiver: r1,
                        method: m1,
                        ty_args: ta1,
                        args: a1,
                    },
                ) = (&es[0].kind, &es[1].kind)
                && m0 == "map"
                && m1 == "map"
                && a0.len() == 1
                && a1.len() == 1
                && let (
                    ExprKind::Path {
                        segs: s0,
                        parent_ty_args: pta0,
                        ty_args: vta0,
                    },
                    ExprKind::Path {
                        segs: s1,
                        parent_ty_args: pta1,
                        ty_args: vta1,
                    },
                ) = (&a0[0].kind, &a1[0].kind)
                && pta0.is_empty()
                && vta0.is_empty()
                && pta1.is_empty()
                && vta1.is_empty()
                && let (Some((g0, vi0)), Some((g1, vi1))) = (
                    self.sema.resolve_generic_enum_variant_path(s0, self.mod_id),
                    self.sema.resolve_generic_enum_variant_path(s1, self.mod_id),
                )
                && g0 == g1
                && vi0 != vi1
                && vi0 < 2
                && vi1 < 2
                && self.sema.generic_types[g0.0 as usize].generics.len() == 2
            {
                let hr0 = self.check_expr(r0, None)?;
                let hr1 = self.check_expr(r1, None)?;
                if let (Some(o0), Some(o1)) = (
                    self.sema.resolve_assoc_type(hr0.ty, Some(ft), "Output"),
                    self.sema.resolve_assoc_type(hr1.ty, Some(ft), "Output"),
                ) && let Ok(shared) = self.sema.instantiate_generic_type_mono(
                    g0,
                    if vi0 == 0 {
                        vec![MonoArg::Type(o0), MonoArg::Type(o1)]
                    } else {
                        vec![MonoArg::Type(o1), MonoArg::Type(o0)]
                    },
                    receiver.span,
                ) {
                    let prev_csig = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                    let hm0 = self
                        .check_method_call_on_hir(hr0, r0.span, m0, ta0, a0, None, es[0].span, 0);
                    let hm1 = hm0.and_then(|he0| {
                        self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                        self.check_method_call_on_hir(
                            hr1, r1.span, m1, ta1, a1, None, es[1].span, 0,
                        )
                        .map(|he1| (he0, he1))
                    });
                    self.expected_closure_sig = prev_csig;
                    let (he0, he1) = hm1?;
                    let tup_ty = self.sema.types.intern_tuple(vec![he0.ty, he1.ty]);
                    let hrecv = HirExpr {
                        kind: HirExprKind::TupleInit(vec![he0, he1]),
                        ty: tup_ty,
                        span: receiver.span,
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
            }
        }

        // Tuple `.merge()` (e.g. `((&mut s1).map(Some), (&mut s2).map(|_| None)).merge()`):
        // check concrete stream elements first to learn their shared `Stream::Item`, then pass
        // that item type as closure return hint into sibling `.map(|_| None)` elements.
        if method == "merge"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Tuple(es) = &receiver.kind
            && es.len() >= 2
        {
            let is_deferred_stream_map = |e: &Expr| {
                matches!(
                    &e.kind,
                    ExprKind::MethodCall { method: m, args: ma, .. }
                        if m == "map"
                            && ma.len() == 1
                            && match &ma[0].kind {
                                ExprKind::Closure { body, .. } => {
                                    expr_needs_inference_hint(body) || is_bare_none_path(body)
                                }
                                ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && segs.len() >= 2 =>
                                {
                                    if let Some((egid, v_idx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                        && let crate::rust::sema::generics::GenericTypeKind::Enum(ed) =
                                            &self.sema.generic_types[egid.0 as usize].kind
                                        && let Some(var) = ed.variants.get(v_idx)
                                    {
                                        let field_mentions = |gp_name: &str| match &var.kind {
                                            StructKind::Unit => false,
                                            StructKind::Tuple(tfs) => tfs.iter().any(|tf| {
                                                super::ast_util::type_expr_mentions_ident(
                                                    &tf.ty, gp_name,
                                                )
                                            }),
                                            StructKind::Named(nfs) => nfs.iter().any(|nf| {
                                                super::ast_util::type_expr_mentions_ident(
                                                    &nf.ty, gp_name,
                                                )
                                            }),
                                        };
                                        self.sema.generic_types[egid.0 as usize]
                                            .generics
                                            .iter()
                                            .any(|gp| match gp {
                                                GenericParam::Type { name, .. }
                                                | GenericParam::Const { name, .. } => {
                                                    !field_mentions(name)
                                                }
                                            })
                                    } else {
                                        false
                                    }
                                }
                                _ => false,
                            }
                )
            };
            let deferred_flags: Vec<bool> = es.iter().map(is_deferred_stream_map).collect();
            if deferred_flags.iter().any(|&d| d) && deferred_flags.iter().any(|&d| !d) {
                let mut h_elems: Vec<Option<HirExpr>> = vec![None; es.len()];
                let mut elem_tys: Vec<TypeId> = vec![TY_UNIT; es.len()];
                let mut shared_item: Option<TypeId> = None;
                for (i, e) in es.iter().enumerate() {
                    if !deferred_flags[i] {
                        let he = self.check_expr(e, None)?;
                        if shared_item.is_none() {
                            shared_item = self.sema.resolve_assoc_type(he.ty, None, "Item");
                        }
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                for (i, e) in es.iter().enumerate() {
                    if deferred_flags[i] {
                        let he = if let Some(item_ty) = shared_item
                            && let ExprKind::MethodCall {
                                receiver: mr,
                                method: mm,
                                ty_args: mta,
                                args: margs,
                            } = &e.kind
                        {
                            let hmr = self.check_expr(mr, None)?;
                            let prev_csig = self.expected_closure_sig.take();
                            self.expected_closure_sig = Some((Vec::new(), Some(item_ty)));
                            let res = self.check_method_call_on_hir(
                                hmr, mr.span, mm, mta, margs, None, e.span, 0,
                            );
                            self.expected_closure_sig = prev_csig;
                            res?
                        } else {
                            self.check_expr(e, None)?
                        };
                        elem_tys[i] = he.ty;
                        h_elems[i] = Some(he);
                    }
                }
                let tup_ty = self.sema.types.intern_tuple(elem_tys);
                let hrecv = HirExpr {
                    kind: HirExprKind::TupleInit(h_elems.into_iter().map(Option::unwrap).collect()),
                    ty: tup_ty,
                    span: receiver.span,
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
            } else if es.len() == 2
                && deferred_flags.iter().all(|&d| d)
                && let (
                    ExprKind::MethodCall {
                        receiver: r0,
                        method: m0,
                        ty_args: ta0,
                        args: a0,
                    },
                    ExprKind::MethodCall {
                        receiver: r1,
                        method: m1,
                        ty_args: ta1,
                        args: a1,
                    },
                ) = (&es[0].kind, &es[1].kind)
                && m0 == "map"
                && m1 == "map"
                && a0.len() == 1
                && a1.len() == 1
                && let (
                    ExprKind::Path {
                        segs: s0,
                        parent_ty_args: pta0,
                        ty_args: vta0,
                    },
                    ExprKind::Path {
                        segs: s1,
                        parent_ty_args: pta1,
                        ty_args: vta1,
                    },
                ) = (&a0[0].kind, &a1[0].kind)
                && pta0.is_empty()
                && vta0.is_empty()
                && pta1.is_empty()
                && vta1.is_empty()
                && let (Some((g0, vi0)), Some((g1, vi1))) = (
                    self.sema.resolve_generic_enum_variant_path(s0, self.mod_id),
                    self.sema.resolve_generic_enum_variant_path(s1, self.mod_id),
                )
                && g0 == g1
                && vi0 != vi1
            {
                let hr0 = self.check_expr(r0, None)?;
                let hr1 = self.check_expr(r1, None)?;
                let tpl = self.sema.generic_types[g0.0 as usize].clone();
                if let GenericTypeKind::Enum(ed) = &tpl.kind
                    && let (Some(i0), Some(i1)) = (
                        self.sema.resolve_assoc_type(hr0.ty, None, "Item"),
                        self.sema.resolve_assoc_type(hr1.ty, None, "Item"),
                    )
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (vi, it) in [(vi0, i0), (vi1, i1)] {
                        if let StructKind::Tuple(tfs) = &ed.variants[vi].kind
                            && tfs.len() == 1
                        {
                            self.sema.unify_type_expr(
                                &tfs[0].ty,
                                it,
                                &tpl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    let peels_to_deferred_vec = |e: &Expr| -> bool {
                        let mut cur = e;
                        while let ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } = &cur.kind
                        {
                            cur = inner;
                        }
                        if let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &cur.kind
                            && segs.len() == 1
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && let Some((lid, _)) = self.lookup_local(&segs[0])
                        {
                            self.deferred_empty_vecs.contains_key(&lid)
                        } else {
                            false
                        }
                    };
                    if peels_to_deferred_vec(r0) || peels_to_deferred_vec(r1) {
                        for gp in &tpl.generics {
                            if let GenericParam::Type { name, .. } = gp {
                                inf_t.entry(name.clone()).or_insert(TY_UNIT);
                            }
                        }
                    }
                    if let Ok((_, margs)) = self.finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        receiver.span,
                    ) && let Ok(shared) =
                        self.sema
                            .instantiate_generic_type_mono(g0, margs, receiver.span)
                    {
                        let prev_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                        let hm0 = self.check_method_call_on_hir(
                            hr0, r0.span, m0, ta0, a0, None, es[0].span, 0,
                        );
                        let hm1 = hm0.and_then(|he0| {
                            self.expected_closure_sig = Some((Vec::new(), Some(shared)));
                            self.check_method_call_on_hir(
                                hr1, r1.span, m1, ta1, a1, None, es[1].span, 0,
                            )
                            .map(|he1| (he0, he1))
                        });
                        self.expected_closure_sig = prev_csig;
                        let (he0, he1) = hm1?;
                        let tup_ty = self.sema.types.intern_tuple(vec![he0.ty, he1.ty]);
                        let hrecv = HirExpr {
                            kind: HirExprKind::TupleInit(vec![he0, he1]),
                            ty: tup_ty,
                            span: receiver.span,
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
                }
            }
        }

        // Builder chain `base.probe(|res| ...).enter(|ecx| ...)` where `probe<F, T>` has
        // `F: FnOnce(&Result<T, NoSolution>) -> ProbeKind<I>` and `T` is determined by
        // `.enter`'s expected return type, explicit closure return type, or closure body.
        if matches!(
            method,
            "enter"
                | "enter_single_candidate"
                | "enter_without_propagated_nested_goals"
                | "enter_inner"
        ) && !args.is_empty()
            && let ExprKind::MethodCall {
                receiver: p_base,
                method: p_method,
                ty_args: p_ty_args,
                args: p_args,
            } = &receiver.kind
            && p_method == "probe"
            && p_ty_args.is_empty()
            && p_args.len() == 1
            && let ExprKind::Closure {
                params: pc_params, ..
            } = &p_args[0].kind
            && pc_params.len() == 1
            && pc_params[0].ty.is_none()
        {
            let h_base = self.check_expr(p_base, None)?;
            let base_self_ty = self.sema.types.deref_inner(h_base.ty).unwrap_or(h_base.ty);
            let probe_info = self
                .sema
                .find_generic_impl_method(base_self_ty, "probe")
                .and_then(|(_, imp_subst, fdecl, _, imp_mod, _)| {
                    if fdecl.generics.len() != 2 {
                        return None;
                    }
                    let mut fb_opt = None;
                    let mut t_name_opt = None;
                    for gp in &fdecl.generics {
                        if let GenericParam::Type { name, fn_bound, .. } = gp {
                            if let Some(fb) = fn_bound {
                                fb_opt = Some(fb.clone());
                            } else {
                                t_name_opt = Some(name.clone());
                            }
                        }
                    }
                    let fb = fb_opt?;
                    let t_name = t_name_opt?;
                    if fb.params.len() != 1
                        || !super::ast_util::type_expr_mentions_ident(&fb.params[0], &t_name)
                    {
                        return None;
                    }
                    Some((imp_subst, imp_mod, fb, t_name))
                });
            if let Some((imp_subst, imp_mod, fb, t_name)) = probe_info {
                let extract_res_ok = |sema: &Sema, ty: TypeId| -> Option<TypeId> {
                    if let TypeKind::Enum(et) = sema.types.get(ty)
                        && (et.name == "Result" || et.name.starts_with("Result<"))
                    {
                        et.variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty)
                    } else {
                        None
                    }
                };
                let ecx_param_ty = if matches!(
                    self.sema.types.get(h_base.ty),
                    TypeKind::Ref { mutable: true, .. }
                ) {
                    h_base.ty
                } else {
                    self.sema.types.intern_ref(true, base_self_ty)
                };
                let mut ok_ty = expected.and_then(|exp| {
                    let res_ty = if method == "enter_single_candidate" {
                        if let TypeKind::Tuple(tt) = self.sema.types.get(exp) {
                            *tt.elems.first()?
                        } else {
                            return None;
                        }
                    } else {
                        exp
                    };
                    extract_res_ok(self.sema, res_ty)
                });
                if ok_ty.is_none()
                    && let ExprKind::Closure {
                        params: ec_params,
                        ret: ec_ret,
                        body: ec_body,
                        ..
                    } = &args[0].kind
                {
                    if let Some(rte) = ec_ret.as_deref()
                        && !super::type_expr_has_infer(rte)
                        && let Ok(rty) = self.sema.resolve_type(rte, self.mod_id, self.self_ty)
                    {
                        ok_ty = extract_res_ok(self.sema, rty);
                    }
                    if ok_ty.is_none() && ec_params.len() == 1 {
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&ec_params[0].pat, ecx_param_ty, "");
                        fn infer_enter_ok(this: &mut BodyChecker<'_>, e: &Expr) -> Option<TypeId> {
                            match &e.kind {
                                ExprKind::Block { block, .. } => {
                                    let bmark = this.hint_env.len();
                                    for st in &block.stmts {
                                        if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                            let bty = ty
                                                .as_ref()
                                                .filter(|te| !super::type_expr_has_infer(te))
                                                .and_then(|te| {
                                                    this.sema
                                                        .resolve_type(te, this.mod_id, this.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    init.as_ref()
                                                        .and_then(|ie| this.quick_infer_expr_ty(ie))
                                                });
                                            if let Some(bt) = bty {
                                                this.push_pat_hint_bindings(pat, bt, "");
                                            }
                                        }
                                    }
                                    let res =
                                        block.tail.as_deref().and_then(|t| infer_enter_ok(this, t));
                                    this.hint_env.truncate(bmark);
                                    res
                                }
                                ExprKind::MethodCall {
                                    receiver, method, ..
                                } if method == "map_err" => infer_enter_ok(this, receiver),
                                ExprKind::Call { callee, args }
                                    if args.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if segs.last().map(String::as_str) == Some("Ok")
                                        ) =>
                                {
                                    this.quick_infer_expr_ty(&args[0])
                                }
                                _ => {
                                    let ty = this.quick_infer_expr_ty(e)?;
                                    if let TypeKind::Enum(et) = this.sema.types.get(ty)
                                        && (et.name == "Result" || et.name.starts_with("Result<"))
                                    {
                                        et.variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                    } else {
                                        None
                                    }
                                }
                            }
                        }
                        ok_ty = infer_enter_ok(self, ec_body);
                        self.hint_env.truncate(mark);
                    }
                }
                if let Some(ok_t) = ok_ty {
                    let mut inf_t = BTreeMap::new();
                    inf_t.insert(t_name, ok_t);
                    let empty_c = BTreeMap::new();
                    if let Some(p0_ty) = self.try_resolve_under(
                        &fb.params[0],
                        imp_mod,
                        Some(base_self_ty),
                        Some(&imp_subst),
                        &inf_t,
                        &empty_c,
                    ) {
                        let pret_ty = fb.ret.as_deref().and_then(|rte| {
                            self.try_resolve_under(
                                rte,
                                imp_mod,
                                Some(base_self_ty),
                                Some(&imp_subst),
                                &inf_t,
                                &empty_c,
                            )
                        });
                        let prev_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some((vec![p0_ty], pret_ty));
                        let h_probe_res = self.check_method_call_on_hir(
                            h_base,
                            p_base.span,
                            p_method,
                            p_ty_args,
                            p_args,
                            None,
                            receiver.span,
                            0,
                        );
                        self.expected_closure_sig = prev_csig;
                        let h_probe = h_probe_res?;
                        return self.check_method_call_on_hir(
                            h_probe,
                            receiver.span,
                            method,
                            ty_args,
                            args,
                            expected,
                            span,
                            0,
                        );
                    }
                }
            }
            let h_probe = self.check_method_call_on_hir(
                h_base,
                p_base.span,
                p_method,
                p_ty_args,
                p_args,
                None,
                receiver.span,
                0,
            )?;
            return self.check_method_call_on_hir(
                h_probe,
                receiver.span,
                method,
                ty_args,
                args,
                expected,
                span,
                0,
            );
        }

        // Builder chain rooted at `Type::default()` / `Type::new()` whose single unbound
        // closure type parameter `F: Fn(...)` is determined by a later `.paint(|...| ...)`
        // method (e.g. `Canvas::default().background_color(...).paint(|ctx| ...)`).
        if method != "collect"
            && ty_args.is_empty()
            && args.len() == 1
            && matches!(args[0].kind, ExprKind::Closure { .. })
            && matches!(
                receiver.kind,
                ExprKind::MethodCall { .. } | ExprKind::Call { .. }
            )
            && let Some((eff_gid, f_name, f_fn_bound, imp_mod)) = {
                let mut root = receiver;
                for _ in 0..12 {
                    if let ExprKind::MethodCall { receiver: r, .. } = &root.kind {
                        root = r;
                    } else {
                        break;
                    }
                }
                if let ExprKind::Call {
                    callee,
                    args: rargs,
                } = &root.kind
                    && rargs.is_empty()
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args: rta,
                    } = &callee.kind
                    && segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && rta.is_empty()
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                    let tpl_gens = self.sema.generic_types[eff_gid.0 as usize].generics.clone();
                    if tpl_gens.len() == 1
                        && let GenericParam::Type { name: gp_name, .. } = &tpl_gens[0]
                        && let Some((_, m_imp, m_fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, method)
                        && m_fdecl.params.len() == 2
                        && let FnParam::Typed { ty: arg_pte, .. } = &m_fdecl.params[1]
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &arg_pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && let Some(fb) =
                            m_imp
                                .block
                                .generics
                                .iter()
                                .find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } if name == &psegs[0] => Some(fb.clone()),
                                    _ => None,
                                })
                                .or_else(|| {
                                    m_imp.block.where_trait_bounds.iter().find_map(
                                        |(lhs, tp, ta)| {
                                            if tp.len() == 1
                                                && tp[0] == "__fn_bound"
                                                && matches!(
                                                    &lhs.kind,
                                                    TypeExprKind::Path { segs: ls, args: la }
                                                        if ls.len() == 1
                                                            && la.is_empty()
                                                            && ls[0] == psegs[0]
                                                )
                                                && let Some(GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::ImplFn(fb),
                                                    ..
                                                })) = ta.first()
                                            {
                                                Some(fb.clone())
                                            } else {
                                                None
                                            }
                                        },
                                    )
                                })
                    {
                        Some((eff_gid, gp_name.clone(), fb, m_imp.mod_id))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        {
            let _ = f_name;
            let mut csig_params = Vec::with_capacity(f_fn_bound.params.len());
            let mut csig_ok = true;
            for pte in &f_fn_bound.params {
                if let Ok(pt) = self.sema.resolve_type(pte, imp_mod, None) {
                    csig_params.push(pt);
                } else {
                    csig_ok = false;
                    break;
                }
            }
            let csig_ret = match f_fn_bound.ret.as_deref() {
                None => Some(TY_UNIT),
                Some(rte) => self.sema.resolve_type(rte, imp_mod, None).ok(),
            };
            if csig_ok {
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((csig_params, csig_ret));
                let h_cl_res = self.check_expr(&args[0], None);
                self.expected_closure_sig = prev_csig;
                let h_cl = h_cl_res?;
                if let Ok(cand_ty) = self.sema.instantiate_generic_type_mono(
                    eff_gid,
                    vec![MonoArg::Type(h_cl.ty)],
                    span,
                ) {
                    let hrecv = self.check_expr(receiver, Some(cand_ty))?;
                    let fid_opt = self.sema.get_inherent_method(hrecv.ty, method).or_else(|| {
                        let (gi_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file) =
                            self.sema.find_generic_impl_method(hrecv.ty, method)?;
                        let mono_args: Vec<MonoArg> = self.sema.generic_impls[gi_idx]
                            .block
                            .generics
                            .iter()
                            .filter_map(|gp| match gp {
                                GenericParam::Type { name, .. } => {
                                    imp_subst.types.get(name).copied().map(MonoArg::Type)
                                }
                                GenericParam::Const { name, .. } => imp_subst
                                    .consts
                                    .get(name)
                                    .copied()
                                    .map(|(v, _)| MonoArg::Const(v)),
                            })
                            .collect();
                        self.sema
                            .instantiate_mono_fn(
                                MonoFnKey::ImplMethod {
                                    impl_idx: gi_idx,
                                    method_name: String::from(method),
                                },
                                mono_args,
                                fn_mod,
                                fn_file,
                                Some(hrecv.ty),
                                &fdecl,
                                &fattrs,
                                imp_subst,
                                span,
                            )
                            .ok()
                    });
                    if let Some(fid) = fid_opt {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        if sig.params.len() == 2 {
                            let h_arg = self.coerce_expr(h_cl, sig.params[1])?;
                            let self_expr = if let Some((want_ref, want_mut)) = sig.self_param
                                && want_ref
                            {
                                self.make_ref_expr(hrecv, want_mut, sig.params[0], receiver.span)
                            } else {
                                hrecv
                            };
                            return Ok(HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: fid,
                                    args: vec![self_expr, h_arg],
                                },
                                ty: sig.ret,
                                span,
                            });
                        }
                    }
                }
            }
        }
        // If `collect()` has no turbofish and no concrete `expected`, check partial type
        // annotation (`let v: Vec<_> = ...collect()` or `opt.map(|p| ...collect()).unwrap_or_default()`).
        if method == "collect"
            && ty_args.is_empty()
            && args.is_empty()
            && expected.is_none()
            && let Some((pr_mod, pr_te, _)) = self.expected_partial_ty.clone().or_else(|| {
                (self.scopes.len() <= 2)
                    .then(|| self.partial_rpit_ret.clone())
                    .flatten()
            })
            && pr_mod == self.mod_id
        {
            let prev_ep = self.expected_partial_ty.take();
            let hrecv = self.check_expr(receiver, None);
            self.expected_partial_ty = prev_ep;
            let hrecv = hrecv?;
            let synthetic_targs = vec![GenericArg::Type(pr_te)];
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                method,
                &synthetic_targs,
                args,
                None,
                span,
                0,
            );
        }

        let incoming_try_ok = self.try_ok_hint;
        let incoming_try_err = self.try_err_hint;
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
        } else if expected.is_none()
            && method == "collect"
            && args.is_empty()
            && let Some(ok_ty) = incoming_try_ok
            && let Some(GenericArg::Type(te)) = ty_args.first()
            && super::ast_util::type_expr_has_infer(te)
            && let TypeExprKind::Path { segs, .. } = &te.kind
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
        {
            let gid = self.unwrap_generic_type_alias(raw_gid);
            if Some(gid) == self.sema.core_option_gid() {
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ok_ty)], span)
                    .ok()
            } else if Some(gid) == self.sema.core_result_gid() {
                let map_and_then_err = if let ExprKind::MethodCall {
                    receiver: map_recv,
                    method: rm,
                    args: rargs,
                    ..
                } = &receiver.kind
                    && rm == "map"
                    && rargs.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &rargs[0].kind
                    && cparams.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    && let ExprKind::MethodCall {
                        receiver: at_recv,
                        method: at_m,
                        ..
                    } = &cbody.kind
                    && matches!(at_m.as_str(), "and_then" | "map")
                    && super::is_var_path(at_recv, pname)
                    && let Some(item_ty) = self
                        .quick_infer_expr_ty(map_recv)
                        .and_then(|mr_ty| {
                            let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                            self.sema.resolve_assoc_type(mr_ty, Some(it_tid), "Item")
                        })
                        .or_else(|| self.infer_for_iter_elem_ty(map_recv, false))
                    && let TypeKind::Enum(iet) = self.sema.types.get(item_ty)
                {
                    iet.variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    None
                };
                let iter_item_err = self
                    .quick_infer_expr_ty(receiver)
                    .and_then(|r_ty| {
                        let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                        self.sema.resolve_assoc_type(r_ty, Some(it_tid), "Item")
                    })
                    .or_else(|| self.infer_for_iter_elem_ty(receiver, false))
                    .and_then(|item_ty| match self.sema.types.get(item_ty) {
                        TypeKind::Enum(iet) => iet
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    });
                let err_ty = map_and_then_err
                    .or(iter_item_err)
                    .or(self.try_err_hint)
                    .or_else(|| {
                        if !self.is_inferring_ret
                            && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                        {
                            et.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    });
                err_ty.and_then(|et| {
                    self.sema
                        .instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(et)],
                            span,
                        )
                        .ok()
                })
            } else {
                None
            }
        } else {
            expected
        };
        let mut hrecv = if recv_exp.is_none()
            && method == "next"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = eff_expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, .. }
                    if matches!(rm.as_str(), "map" | "filter_map" | "flat_map")
            ) {
            self.check_iter_expr_with_item_hint(receiver, sv.fields[0].ty)?
        } else if recv_exp.is_none()
            && method == "collect"
            && args.is_empty()
            && ty_args.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: c_segs,
                        args: c_args,
                    },
                ..
            }) = &ty_args[0]
            && c_args.len() == 2
            && matches!(c_segs.last().map(String::as_str), Some("Result"))
            && let GenericArg::Type(ok_te) = &c_args[0]
            && let GenericArg::Type(err_te) = &c_args[1]
            && super::type_expr_has_infer(err_te)
            && let TypeExprKind::Path {
                segs: ok_segs,
                args: ok_args,
            } = &ok_te.kind
            && ok_args.len() == 1
            && let GenericArg::Type(elem_te) = &ok_args[0]
            && !super::type_expr_has_infer(elem_te)
            && self
                .sema
                .resolve_generic_type_path(ok_segs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == self.sema.core_vec_gid()
            && let ExprKind::MethodCall {
                receiver: ii_recv,
                method: ii_m,
                ty_args: ii_ta,
                args: ii_args,
            } = &receiver.kind
            && ii_m == "into_iter"
            && ii_ta.is_empty()
            && ii_args.is_empty()
            && let Ok(h_ii_recv) = self.check_expr(ii_recv, None)
            && self
                .sema
                .find_generic_impl_method(h_ii_recv.ty, "into_iter")
                .is_some_and(|(_, _, fd, ..)| fd.generics.len() == 1)
        {
            let synthetic_ii = vec![GenericArg::Type(elem_te.clone())];
            self.check_method_call_on_hir(
                h_ii_recv,
                ii_recv.span,
                ii_m,
                &synthetic_ii,
                ii_args,
                None,
                receiver.span,
                0,
            )?
        } else if recv_exp.is_none()
            && matches!(method, "collect" | "collect_vec")
            && args.is_empty()
            && let Some(item_ty) = {
                let saved_tok = self.try_ok_hint;
                if self.try_ok_hint.is_none() {
                    self.try_ok_hint = incoming_try_ok;
                }
                let r = self.infer_collect_elem_ty(receiver, ty_args, eff_expected);
                self.try_ok_hint = saved_tok;
                r
            }
        {
            self.check_iter_expr_with_item_hint(receiver, item_ty)?
        } else if recv_exp.is_none()
            && method == "reduce"
            && args.len() == 2
            && ty_args.is_empty()
            && let Some(exp_ty) = eff_expected
        {
            self.check_iter_expr_with_item_hint(receiver, exp_ty)?
        } else if recv_exp.is_none()
            && matches!(
                method,
                "map"
                    | "flat_map"
                    | "filter_map"
                    | "for_each"
                    | "filter"
                    | "any"
                    | "all"
                    | "inspect"
                    | "find"
                    | "find_map"
            )
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && let Some(tup_arity) = {
                let mut cur_p = &cparams[0].pat;
                while let PatKind::Ref { inner, .. } = &cur_p.kind {
                    cur_p = inner;
                }
                match &cur_p.kind {
                    PatKind::Tuple {
                        elems,
                        rest_pos: None,
                    } if !elems.is_empty() => Some(elems.len()),
                    _ => None,
                }
            }
            && let Some((tup_recv, tup_m, tup_span, wrappers)) = {
                let mut cur = receiver;
                let mut wraps: Vec<(&str, &[GenericArg], &[Expr], Span)> = Vec::new();
                let mut found_tup = None;
                for _ in 0..8 {
                    let ExprKind::MethodCall {
                        receiver: r,
                        method: m,
                        ty_args: mta,
                        args: ma,
                    } = &cur.kind
                    else {
                        break;
                    };
                    if matches!(
                        m.as_str(),
                        "tuples" | "tuple_combinations" | "tuple_windows"
                    ) && mta.is_empty()
                        && ma.is_empty()
                    {
                        found_tup = Some((r.as_ref(), m.as_str(), cur.span, wraps));
                        break;
                    }
                    if matches!(
                        m.as_str(),
                        "take" | "skip" | "rev" | "step_by" | "last" | "next" | "nth" | "fuse"
                    ) && mta.is_empty()
                    {
                        wraps.push((m.as_str(), mta.as_slice(), ma.as_slice(), cur.span));
                        cur = r;
                    } else {
                        break;
                    }
                }
                found_tup
            }
        {
            let h_inner = self.check_expr(tup_recv, None)?;
            let item_ty = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|it_tid| {
                    self.sema
                        .resolve_assoc_type(h_inner.ty, Some(it_tid), "Item")
                })
                .or_else(|| {
                    self.sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|ii_tid| {
                            self.sema
                                .resolve_assoc_type(h_inner.ty, Some(ii_tid), "Item")
                        })
                });
            let ret_exp = item_ty.and_then(|ity| {
                let tup_ty = self.sema.types.intern_tuple(vec![ity; tup_arity]);
                let in_scope_tid = self
                    .sema
                    .resolve_trait_path(&[String::from("Itertools")], self.mod_id);
                let (_, _, fdecl, _, fn_mod, _) = in_scope_tid
                    .and_then(|tid| {
                        self.sema
                            .find_trait_impl_method_ex(h_inner.ty, tup_m, Some(tid), &[], true)
                    })
                    .or_else(|| {
                        self.sema
                            .find_trait_impl_method_ex(h_inner.ty, tup_m, None, &[], true)
                    })?;
                let ret_te = fdecl.ret.as_ref()?;
                let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind else {
                    return None;
                };
                let rgid = self
                    .sema
                    .resolve_generic_type_path(rsegs, fn_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                self.sema
                    .instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(h_inner.ty), MonoArg::Type(tup_ty)],
                        tup_span,
                    )
                    .ok()
            });
            let mut h_cur = self.check_method_call_on_hir(
                h_inner,
                tup_recv.span,
                tup_m,
                &[],
                &[],
                ret_exp,
                tup_span,
                0,
            )?;
            let mut prev_span = tup_span;
            for (wm, wta, wa, wsp) in wrappers.into_iter().rev() {
                h_cur =
                    self.check_method_call_on_hir(h_cur, prev_span, wm, wta, wa, None, wsp, 0)?;
                prev_span = wsp;
            }
            h_cur
        } else if recv_exp.is_none()
            && method == "fold"
            && args.len() == 2
            && ty_args.is_empty()
            && let Some(exp_ty) = eff_expected.or_else(|| self.quick_infer_expr_ty(&args[0]))
            && let ExprKind::Closure {
                params: cparams,
                body: fbody,
                ..
            } = &args[1].kind
            && cparams.len() == 2
            && let PatKind::Ident {
                name: item_nm,
                subpat: None,
                ..
            } = &cparams[1].pat.kind
            && let Some(fold_item_ty) = {
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(&cparams[0].pat, exp_ty, "");
                let direct = self
                    .scan_expr_for_var_hint(item_nm, fbody)
                    .filter(|&t| !self.sema.types.is_unsized(t));
                let inferred = direct.or_else(|| {
                    if let TypeKind::Tuple(ts) = self.sema.types.get(exp_ty).clone()
                        && !ts.elems.is_empty()
                    {
                        fn scan_tuple_slot_binop(
                            this: &mut BodyChecker<'_>,
                            e: &Expr,
                            var: &str,
                            slots: &mut [Option<TypeId>],
                        ) {
                            let match_var_idx = |ex: &Expr| -> Option<usize> {
                                if let ExprKind::Field {
                                    base,
                                    field: FieldName::Index(fi),
                                } = &ex.kind
                                    && super::ast_util::is_var_path(base, var)
                                {
                                    Some(*fi as usize)
                                } else {
                                    None
                                }
                            };
                            match &e.kind {
                                ExprKind::Binary {
                                    op:
                                        BinOpKind::Add
                                        | BinOpKind::Sub
                                        | BinOpKind::Mul
                                        | BinOpKind::Div
                                        | BinOpKind::Rem
                                        | BinOpKind::BitAnd
                                        | BinOpKind::BitOr
                                        | BinOpKind::BitXor,
                                    lhs,
                                    rhs,
                                } => {
                                    if let Some(fi) = match_var_idx(lhs)
                                        && fi < slots.len()
                                        && slots[fi].is_none()
                                        && let Some(rt) = this.quick_infer_expr_ty(rhs)
                                        && this.sema.types.is_numeric(rt)
                                    {
                                        slots[fi] = Some(rt);
                                    } else if let Some(fi) = match_var_idx(rhs)
                                        && fi < slots.len()
                                        && slots[fi].is_none()
                                        && let Some(lt) = this.quick_infer_expr_ty(lhs)
                                        && this.sema.types.is_numeric(lt)
                                    {
                                        slots[fi] = Some(lt);
                                    }
                                    scan_tuple_slot_binop(this, lhs, var, slots);
                                    scan_tuple_slot_binop(this, rhs, var, slots);
                                }
                                ExprKind::Tuple(es) => {
                                    for x in es {
                                        scan_tuple_slot_binop(this, x, var, slots);
                                    }
                                }
                                ExprKind::Block { block, .. } => {
                                    for st in &block.stmts {
                                        match &st.kind {
                                            StmtKind::Expr { expr, .. } => {
                                                scan_tuple_slot_binop(this, expr, var, slots);
                                            }
                                            StmtKind::Let { init: Some(ie), .. } => {
                                                scan_tuple_slot_binop(this, ie, var, slots);
                                            }
                                            _ => {}
                                        }
                                    }
                                    if let Some(t) = block.tail.as_deref() {
                                        scan_tuple_slot_binop(this, t, var, slots);
                                    }
                                }
                                _ => {}
                            }
                        }
                        let mut slots = vec![None; ts.elems.len()];
                        scan_tuple_slot_binop(self, fbody, item_nm, &mut slots);
                        if slots.iter().all(Option::is_some) {
                            Some(
                                self.sema
                                    .types
                                    .intern_tuple(slots.into_iter().flatten().collect()),
                            )
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                });
                self.hint_env.truncate(mark);
                inferred
            }
        {
            self.check_iter_expr_with_item_hint(receiver, fold_item_ty)?
        } else if recv_exp.is_none()
            && method == "try_collect"
            && args.is_empty()
            && let Some(target_b) = incoming_try_ok.or_else(|| {
                expected.and_then(|et| {
                    if let TypeKind::Enum(en) = self.sema.types.get(et)
                        && let Some(v) = en
                            .variants
                            .iter()
                            .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                    {
                        Some(v.fields[0].ty)
                    } else {
                        None
                    }
                })
            })
            && let Some(elem_ty) = self.infer_collect_elem_ty(receiver, &[], Some(target_b))
        {
            let saved_tok = self.try_ok_hint;
            self.try_ok_hint = Some(elem_ty);
            let r = self.check_expr(receiver, None);
            self.try_ok_hint = saved_tok;
            r?
        } else if recv_exp.is_none()
            && method == "unzip"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Tuple(ts) = self.sema.types.get(exp_ty).clone()
            && ts.elems.len() == 2
            && let Some(ogid) = self.sema.core_option_gid()
            && let (Some(a), Some(b)) = (
                self.sema
                    .mono_type_origin
                    .get(&ts.elems[0])
                    .and_then(|(g, ma)| {
                        (*g == ogid)
                            .then(|| match ma.first() {
                                Some(MonoArg::Type(t)) => Some(*t),
                                _ => None,
                            })
                            .flatten()
                    }),
                self.sema
                    .mono_type_origin
                    .get(&ts.elems[1])
                    .and_then(|(g, ma)| {
                        (*g == ogid)
                            .then(|| match ma.first() {
                                Some(MonoArg::Type(t)) => Some(*t),
                                _ => None,
                            })
                            .flatten()
                    }),
            )
            && self.infer_for_iter_elem_ty(receiver, false).is_none()
            && let pair_ty = self.sema.types.intern_tuple(vec![a, b])
            && let Ok(opt_pair) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(pair_ty)], span)
        {
            self.check_expr(receiver, Some(opt_pair))?
        } else if recv_exp.is_none()
            && method == "unzip"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Tuple(ts) = self.sema.types.get(exp_ty).clone()
            && ts.elems.len() == 2
            && let (Some(a), Some(b)) = (
                self.infer_collect_elem_ty(receiver, &[], Some(ts.elems[0])),
                self.infer_collect_elem_ty(receiver, &[], Some(ts.elems[1])),
            )
        {
            let pair_ty = self.sema.types.intern_tuple(vec![a, b]);
            self.check_iter_expr_with_item_hint(receiver, pair_ty)?
        } else if recv_exp.is_none()
            && matches!(method, "sum" | "product")
            && args.is_empty()
            && let Some(sum_ty) = ty_args
                .first()
                .and_then(|ga| match ga {
                    GenericArg::Type(te) if !super::type_expr_has_infer(te) => {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                    }
                    _ => None,
                })
                .or(eff_expected)
            && self.sema.types.is_numeric(sum_ty)
            && !self
                .infer_for_iter_elem_ty(receiver, false)
                .is_some_and(|it| self.sema.types.deref_inner(it) == Some(sum_ty))
        {
            self.check_iter_expr_with_item_hint(receiver, sum_ty)?
        } else if recv_exp.is_none()
            && method == "chain"
            && ty_args.is_empty()
            && args.len() == 1
            && (expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver)
                || {
                    let mut cur = receiver;
                    while let ExprKind::MethodCall { receiver: r, .. } = &cur.kind {
                        cur = r;
                    }
                    is_bare_none_path(cur)
                        || matches!(
                            &cur.kind,
                            ExprKind::Call { callee, args: cargs }
                                if cargs.len() == 1
                                    && (is_untyped_int_expr(&cargs[0])
                                        || super::ast_util::is_untyped_num_lit(&cargs[0]))
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                                            if parent_ty_args.is_empty()
                                                && cta.is_empty()
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("once" | "repeat")
                                                )
                                    )
                        )
                        || matches!(&cur.kind, ExprKind::Array(es)
                        if es.is_empty()
                            || es.iter().any(|e| {
                                expr_needs_inference_hint(e)
                                    || self.expr_has_unbound_generic_ret(e)
                            }))
                })
            && let Some(other_item) = self
                .infer_for_iter_elem_ty(&args[0], false)
                .or_else(|| {
                    let oty = self.quick_infer_expr_ty(&args[0])?;
                    self.sema
                        .core_trait_id("iter", "Iterator")
                        .and_then(|it_tid| self.sema.resolve_assoc_type(oty, Some(it_tid), "Item"))
                        .or_else(|| {
                            let ii_tid = self.sema.core_trait_id("iter", "IntoIterator")?;
                            self.sema.resolve_assoc_type(oty, Some(ii_tid), "Item")
                        })
                })
                .or_else(|| {
                    // `iter.map(|&e| e.try_into()).chain(opt.map(Ok))`: infer `Result<T, E>` from
                    // `opt: Option<T>` + `TryFrom<Src> for T` on the receiver's iterator item.
                    let ExprKind::MethodCall {
                        receiver: opt_recv,
                        method: om,
                        args: oargs,
                        ty_args: ota,
                    } = &args[0].kind
                    else {
                        return None;
                    };
                    if om != "map" || !ota.is_empty() || oargs.len() != 1 {
                        return None;
                    }
                    let ExprKind::Path {
                        segs: ok_segs,
                        parent_ty_args: ok_pta,
                        ty_args: ok_ta,
                    } = &oargs[0].kind
                    else {
                        return None;
                    };
                    if !ok_pta.is_empty()
                        || !ok_ta.is_empty()
                        || ok_segs.last().map(String::as_str) != Some("Ok")
                    {
                        return None;
                    }
                    let opt_ty = self.quick_infer_expr_ty(opt_recv)?;
                    let ok_ty = match self.sema.types.get(opt_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    }?;
                    let ExprKind::MethodCall {
                        receiver: map_recv,
                        method: mm,
                        args: margs,
                        ..
                    } = &receiver.kind
                    else {
                        return None;
                    };
                    if mm != "map" || margs.len() != 1 {
                        return None;
                    }
                    let raw_src = self.infer_for_iter_elem_ty(map_recv, false)?;
                    let src_ty = self.sema.types.deref_inner(raw_src).unwrap_or(raw_src);
                    let tf_tid = self.sema.core_trait_id("convert", "TryFrom")?;
                    let err_ty = self
                        .sema
                        .resolve_assoc_type_with_args(
                            ok_ty,
                            Some(tf_tid),
                            &[src_ty],
                            "Error",
                            &[],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )
                        .or_else(|| {
                            self.sema.resolve_assoc_type_with_args(
                                ok_ty,
                                Some(tf_tid),
                                &[raw_src],
                                "Error",
                                &[],
                                self.mod_id,
                                self.self_ty,
                                span,
                            )
                        })?;
                    let res_gid = self.sema.core_result_gid()?;
                    self.sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                            span,
                        )
                        .ok()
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
                fn iter_chain_has_untyped_root(this: &mut BodyChecker<'_>, e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Range { start, end, .. } => {
                            start.as_deref().is_some_and(is_untyped_int_expr)
                                || end.as_deref().is_some_and(is_untyped_int_expr)
                        }
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr: inner,
                        } => iter_chain_has_untyped_root(this, inner),
                        ExprKind::Array(es) => {
                            es.is_empty()
                                || es.iter().any(|el| {
                                    is_untyped_int_expr(el)
                                        || matches!(
                                            &el.kind,
                                            ExprKind::Tuple(ts)
                                                if ts.iter().any(is_untyped_int_expr)
                                        )
                                })
                        }
                        ExprKind::ArrayRepeat { value, .. } => is_untyped_int_expr(value),
                        ExprKind::Call { .. } => this.expr_has_unbound_generic_ret(e),
                        ExprKind::MethodCall {
                            receiver: r,
                            method: m,
                            args: ma,
                            ty_args: mta,
                        } if m == "iter"
                            && ma.is_empty()
                            && mta.is_empty()
                            && matches!(
                                &r.kind,
                                ExprKind::Field {
                                    base,
                                    field: FieldName::Index(0),
                                } if matches!(
                                    &base.kind,
                                    ExprKind::MethodCall { method: cm, ty_args: cta, args: cargs, .. }
                                        if cm == "as_chunks" && cta.is_empty() && cargs.is_empty()
                                )
                            ) =>
                        {
                            true
                        }
                        ExprKind::MethodCall {
                            method: m,
                            ty_args: mta,
                            ..
                        } if m == "sample_iter" && mta.is_empty() => true,
                        ExprKind::MethodCall {
                            receiver: r,
                            method: m,
                            ..
                        } if matches!(
                            m.as_str(),
                            "filter"
                                | "flat_map"
                                | "inspect"
                                | "take"
                                | "take_while"
                                | "skip"
                                | "skip_while"
                                | "rev"
                                | "cycle"
                                | "peekable"
                                | "fuse"
                                | "step_by"
                                | "iter"
                                | "iter_mut"
                                | "into_iter"
                        ) =>
                        {
                            iter_chain_has_untyped_root(this, r)
                        }
                        _ => false,
                    }
                }
                iter_chain_has_untyped_root(self, receiver)
            }
            && let Some(item_ty) = {
                let (c_arg, pidx, by_ref) = match method {
                    "map" | "flat_map" | "filter_map" | "map_while" | "for_each" | "any"
                    | "all" | "find_map" | "position" | "try_for_each" => {
                        (args.first(), 0usize, false)
                    }
                    "filter" | "find" | "inspect" | "take_while" | "skip_while" | "min_by_key"
                    | "max_by_key" => (args.first(), 0usize, true),
                    "fold" | "try_fold" => (args.get(1), 1usize, false),
                    _ => (None, 0usize, false),
                };
                c_arg.and_then(|ca| {
                    let ExprKind::Closure { params, body, .. } = &ca.kind else {
                        let fty = self.quick_infer_expr_ty(ca)?;
                        let raw_ty = if let Some(ci) = self.sema.closures.get(&fty) {
                            ci.params.get(pidx).copied()?
                        } else if let TypeKind::FnPtr(fp) = self.sema.types.get(fty) {
                            fp.params.get(pidx).copied()?
                        } else {
                            return None;
                        };
                        let it = if by_ref {
                            self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                        } else {
                            raw_ty
                        };
                        return (!self.sema.types.is_unsized(it)).then_some(it);
                    };
                    let cp = params.get(pidx)?;
                    if let Some(te) = &cp.ty
                        && !super::type_expr_has_infer(te)
                        && let Ok(raw_ty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        let it = if by_ref {
                            self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                        } else {
                            raw_ty
                        };
                        if !self.sema.types.is_unsized(it) {
                            return Some(it);
                        }
                    }
                    let tuple_pat_hint: Option<TypeId> = {
                        let inner_pat = match &cp.pat.kind {
                            PatKind::Ref { inner, .. } => inner.as_ref(),
                            _ => &cp.pat,
                        };
                        if let PatKind::Tuple { elems, .. } = &inner_pat.kind
                            && !elems.is_empty()
                        {
                            let root_iter_arr_tup: Option<(bool, &[Expr])> = {
                                let mut cur = receiver;
                                let mut via_iter_ref = false;
                                loop {
                                    match &cur.kind {
                                        ExprKind::MethodCall {
                                            receiver: r,
                                            method: m,
                                            ..
                                        } if matches!(
                                            m.as_str(),
                                            "iter" | "iter_mut" | "into_iter"
                                        ) =>
                                        {
                                            if matches!(m.as_str(), "iter" | "iter_mut") {
                                                via_iter_ref = true;
                                            }
                                            cur = r;
                                        }
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr: inner,
                                        } => cur = inner,
                                        _ => break,
                                    }
                                }
                                if let ExprKind::Array(es) = &cur.kind
                                    && let Some(Expr {
                                        kind: ExprKind::Tuple(ts),
                                        ..
                                    }) = es.first()
                                    && ts.len() == elems.len()
                                {
                                    Some((via_iter_ref, ts.as_slice()))
                                } else {
                                    None
                                }
                            };
                            let mut etys = Vec::with_capacity(elems.len());
                            let mut ok = true;
                            for (eidx, el) in elems.iter().enumerate() {
                                let from_body = if let PatKind::Ident {
                                    name: ename,
                                    subpat: None,
                                    ..
                                } = &el.kind
                                {
                                    self.scan_expr_for_var_hint(ename, body)
                                        .filter(|&et| !self.sema.types.is_unsized(et))
                                } else {
                                    None
                                };
                                let resolved_slot = if let Some(et) = from_body {
                                    if root_iter_arr_tup.is_some_and(|(vr, _)| vr) {
                                        Some(self.sema.types.deref_inner(et).unwrap_or(et))
                                    } else {
                                        Some(et)
                                    }
                                } else if let Some((_, ts)) = root_iter_arr_tup
                                    && !is_untyped_int_expr(&ts[eidx])
                                    && let Some(qt) = self.quick_infer_expr_ty(&ts[eidx])
                                    && !self.sema.types.is_unsized(qt)
                                {
                                    Some(qt)
                                } else {
                                    None
                                };
                                if let Some(et) = resolved_slot {
                                    etys.push(et);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok {
                                Some(self.sema.types.intern_tuple(etys))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };
                    if let Some(tt) = tuple_pat_hint {
                        return Some(tt);
                    }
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
                    let raw = self.scan_expr_for_var_hint(pname, body).or_else(|| {
                        // `buf.as_chunks().0.iter().position(|c| *c == [0, 0])`: infer `[u8; 2]`
                        // from untyped array literal length combined with `buf`'s slice element type.
                        let arr_len = match &body.kind {
                            ExprKind::Binary {
                                op: BinOpKind::Eq | BinOpKind::Ne,
                                lhs,
                                rhs,
                            } => {
                                let other = if matches!(
                                    &lhs.kind,
                                    ExprKind::Unary { op: UnaryOp::Deref, expr }
                                        if super::ast_util::is_var_path(expr, pname)
                                ) || super::ast_util::is_var_path(lhs, pname)
                                {
                                    Some(rhs.as_ref())
                                } else if matches!(
                                    &rhs.kind,
                                    ExprKind::Unary { op: UnaryOp::Deref, expr }
                                        if super::ast_util::is_var_path(expr, pname)
                                ) || super::ast_util::is_var_path(rhs, pname)
                                {
                                    Some(lhs.as_ref())
                                } else {
                                    None
                                };
                                other.and_then(|o| match &o.kind {
                                    ExprKind::Array(es) if !es.is_empty() => Some(es.len() as u64),
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: inner,
                                    } => match &inner.kind {
                                        ExprKind::Array(es) if !es.is_empty() => {
                                            Some(es.len() as u64)
                                        }
                                        _ => None,
                                    },
                                    _ => None,
                                })
                            }
                            _ => None,
                        }?;
                        if let ExprKind::MethodCall {
                            receiver: r_field,
                            method: rm,
                            ..
                        } = &receiver.kind
                            && rm == "iter"
                            && let ExprKind::Field {
                                base: chunks_call,
                                field: FieldName::Index(0),
                            } = &r_field.kind
                            && let ExprKind::MethodCall {
                                receiver: slice_e,
                                method: cm,
                                ..
                            } = &chunks_call.kind
                            && cm == "as_chunks"
                            && let Some(sty) = self.quick_infer_expr_ty(slice_e)
                        {
                            let inner_s = self.sema.types.deref_inner(sty).unwrap_or(sty);
                            let elem = match self.sema.types.get(inner_s) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => self.sema.vec_elem_ty(inner_s),
                            }?;
                            Some(self.sema.types.intern_array(elem, arr_len))
                        } else {
                            None
                        }
                    })?;
                    let it = if by_ref && !peeled_pat_ref {
                        self.sema.types.deref_inner(raw).unwrap_or(raw)
                    } else {
                        raw
                    };
                    (!self.sema.types.is_unsized(it)).then_some(it)
                })
            }
        {
            let saved_rfo_recv = self.arg_future_output.take();
            let saved_tok_iter = self.try_ok_hint;
            if self.try_ok_hint.is_none()
                && matches!(method, "map" | "and_then")
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
                && cparams[0]
                    .ty
                    .as_ref()
                    .is_some_and(|t| !super::ast_util::type_expr_has_infer(t))
            {
                self.try_ok_hint = Some(item_ty);
            }
            let res = self.check_iter_expr_with_item_hint(receiver, item_ty);
            self.try_ok_hint = saved_tok_iter;
            self.arg_future_output = saved_rfo_recv;
            res?
        } else {
            let saved_rfo_recv = self.arg_future_output.take();
            let prev_prov_err_recv = self.provisional_result_err;
            if recv_exp.is_none()
                && matches!(method, "boxed" | "boxed_local")
                && args.is_empty()
                && matches!(receiver.kind, ExprKind::Async { .. })
                && let Some(exp_ty) = expected
                && let Some(fut_tid) = self.sema.core_future_trait_id()
                && let Some(out_ty) = self
                    .sema
                    .resolve_assoc_type(exp_ty, Some(fut_tid), "Output")
            {
                self.arg_future_output = Some(out_ty);
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && matches!(receiver.kind, ExprKind::Async { .. })
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                && let Some(out_ty) = self.scan_expr_for_var_hint(pname, cbody)
                && !self.sema.types.is_unsized(out_ty)
            {
                self.arg_future_output = Some(out_ty);
            }
            if recv_exp.is_none()
                && method == "map_err"
                && args.len() == 1
                && let ExprKind::Field {
                    base,
                    field: FieldName::Named(fnm),
                } = &receiver.kind
                && fnm == "await"
                && matches!(base.kind, ExprKind::Async { .. })
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                && let Some(err_ty) = self.scan_expr_for_var_hint(pname, cbody)
                && !self.sema.types.is_unsized(err_ty)
            {
                self.provisional_result_err = Some(err_ty);
            }
            let prev_try_err_recv = self.try_err_hint;
            let prev_try_ok_recv = self.try_ok_hint;
            let prev_csig_recv = self.expected_closure_sig.take();
            if matches!(method, "map_err" | "or_else") {
                self.try_err_hint = None;
                self.provisional_result_err = None;
                if method == "map_err"
                    && self.try_ok_hint.is_none()
                    && let Some(exp_ty) = eff_expected
                    && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                    && let Some(ov) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    self.try_ok_hint = Some(ov.fields[0].ty);
                }
            }
            if matches!(method, "map" | "and_then")
                && let Some(exp_ty) = eff_expected
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                && let Some(ev) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                self.try_err_hint = Some(ev.fields[0].ty);
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
            {
                if let Some(pty) = &cparams[0].ty
                    && !super::ast_util::type_expr_has_infer(pty)
                    && let Ok(p0) = self.sema.resolve_type(pty, self.mod_id, self.self_ty)
                {
                    self.try_ok_hint = Some(p0);
                } else if cparams[0].ty.is_none()
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &cparams[0].pat.kind
                    && let Some(mapped_ok) = eff_expected
                        .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| {
                                    matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                                })
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                        .or(incoming_try_ok)
                    && let Some(p0) = self.unwrap_var_use(cbody, pname, mapped_ok)
                    && !self.sema.types.is_unsized(p0)
                {
                    self.try_ok_hint = Some(p0);
                }
            }
            if recv_exp.is_none()
                && method == "map"
                && args.len() == 1
                && (matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: rm, args: rargs, ty_args: rta, .. }
                        if matches!(
                            rm.as_str(),
                            "parse"
                                | "try_into"
                                | "copied"
                                | "cloned"
                                | "first_chunk"
                                | "last_chunk"
                        ) && rargs.is_empty()
                            && rta.is_empty()
                ) || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if segs.len() >= 2
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && (self.sema.resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id).is_some()
                                        || self.sema.resolve_trait_path(&segs[..segs.len() - 1], self.mod_id).is_some())
                        )
                ))
                && let ExprKind::Path {
                    segs: fsegs,
                    parent_ty_args: fpta,
                    ty_args: fta,
                } = &args[0].kind
                && fpta.is_empty()
                && fta.is_empty()
            {
                let param0_ty: Option<TypeId> = self
                    .sema
                    .resolve_fn_path(fsegs, self.mod_id, self.self_ty)
                    .and_then(|fid| self.sema.fn_sigs[fid.0 as usize].params.first().copied())
                    .or_else(|| {
                        if fsegs.len() >= 2
                            && let Some(owner_ty) = self.sema.resolve_type_path_or_assoc(
                                &fsegs[..fsegs.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            )
                        {
                            let mname = fsegs.last().unwrap();
                            if self.sema.types.is_int(owner_ty)
                                && matches!(
                                    mname.as_str(),
                                    "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
                                )
                            {
                                Some(
                                    self.sema
                                        .types
                                        .intern_array(TY_U8, self.sema.types.size_of(owner_ty)),
                                )
                            } else {
                                self.sema
                                    .get_inherent_method(owner_ty, mname)
                                    .and_then(|fid| {
                                        self.sema.fn_sigs[fid.0 as usize].params.first().copied()
                                    })
                                    .or_else(|| {
                                        self.sema
                                            .find_trait_impl_method(owner_ty, mname, None)
                                            .and_then(|(_, _, fdecl, _, fn_mod, _)| {
                                                match fdecl.params.first() {
                                                    Some(FnParam::SelfParam {
                                                        is_ref: false,
                                                        ..
                                                    }) => Some(owner_ty),
                                                    Some(FnParam::SelfParam {
                                                        is_ref: true,
                                                        is_mut,
                                                        ..
                                                    }) => Some(
                                                        self.sema
                                                            .types
                                                            .intern_ref(*is_mut, owner_ty),
                                                    ),
                                                    Some(FnParam::Typed { ty, .. }) => self
                                                        .sema
                                                        .resolve_type(ty, fn_mod, Some(owner_ty))
                                                        .ok(),
                                                    None => None,
                                                }
                                            })
                                    })
                            }
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if fsegs.len() >= 2
                            && let Some(wgid) = self
                                .sema
                                .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            && let Some(exp_ty) = eff_expected
                            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            && let ok_ty = ok_v.fields[0].ty
                            && let Some((_, imp, fdecl, _)) = self
                                .sema
                                .find_generic_impl_for_type_template(wgid, fsegs.last().unwrap())
                            && fdecl.params.len() == 1
                            && let Some(ret_te) = &fdecl.ret
                        {
                            let ret_rep =
                                super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let mut all_g = imp.block.generics.clone();
                            all_g.extend(fdecl.generics.iter().cloned());
                            self.sema.unify_type_expr(
                                &ret_rep, ok_ty, &all_g, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                            let p0_te = match fdecl.params.first() {
                                Some(FnParam::SelfParam { is_ref: false, .. }) => {
                                    Some(imp.block.target.clone())
                                }
                                Some(FnParam::SelfParam {
                                    is_ref: true,
                                    is_mut,
                                    span: psp,
                                }) => Some(TypeExpr {
                                    kind: TypeExprKind::Ref {
                                        mutable: *is_mut,
                                        inner: Box::new(imp.block.target.clone()),
                                    },
                                    span: *psp,
                                }),
                                Some(FnParam::Typed { ty: pte, .. }) => Some(
                                    super::ast_util::replace_self_type_expr(pte, &imp.block.target),
                                ),
                                None => None,
                            };
                            p0_te.and_then(|pte| {
                                self.try_resolve_under(&pte, imp.mod_id, None, None, &inf_t, &inf_c)
                            })
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if fsegs.last().map(String::as_str) == Some("into")
                            && fsegs.len() >= 2
                            && self
                                .sema
                                .resolve_trait_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                                == self.sema.core_trait_id("convert", "Into")
                            && let ExprKind::Call { callee, .. } = &receiver.kind
                            && let ExprKind::Path { segs: csegs, .. } = &callee.kind
                            && csegs.len() >= 2
                            && let Some(bgid) = self.sema.core_box_gid()
                            && self
                                .sema
                                .resolve_generic_type_path(&csegs[..csegs.len() - 1], self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                == Some(bgid)
                            && let Some(exp_ty) = eff_expected
                            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            && let Some(inner) = self.sema.rc_inner_ty(ok_v.fields[0].ty)
                        {
                            self.sema
                                .instantiate_generic_type_mono(
                                    bgid,
                                    vec![MonoArg::Type(inner)],
                                    span,
                                )
                                .ok()
                        } else {
                            None
                        }
                    });
                if let Some(p0) = param0_ty {
                    self.try_ok_hint = Some(p0);
                }
            }
            let recv_exp = if recv_exp.is_none()
                && method == "assume_init"
                && args.is_empty()
                && let Some(exp_ty) = eff_expected
                && !self.sema.types.is_unsized(exp_ty)
                && let Some(mu_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("mem"),
                        String::from("MaybeUninit"),
                    ],
                    self.mod_id,
                )
                && let Ok(mu_ty) = self.sema.instantiate_generic_type_mono(
                    mu_gid,
                    vec![MonoArg::Type(exp_ty)],
                    span,
                ) {
                Some(mu_ty)
            } else {
                recv_exp
            };
            let recv_exp = if recv_exp.is_none()
                && method == "contains"
                && args.len() == 1
                && matches!(
                    receiver.kind,
                    ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                )
                && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                && let Some(inner) = self.sema.types.deref_inner(aty)
            {
                Some(self.sema.types.intern_slice(inner))
            } else {
                recv_exp
            };
            let saved_prok_recv = self.provisional_result_ok;
            let prev_nom_ie_recv = self.nom_parser_ie;
            let prev_split_tup_tok = self.split_tuple_try_ok;
            if matches!(method, "with_span" | "with_taken")
                && args.is_empty()
                && self.nom_parser_ie.is_some()
                && self.try_ok_hint.is_none()
                && let Some(ok_t) = incoming_try_ok
            {
                let inner_ok = match self.sema.types.get(ok_t) {
                    TypeKind::Tuple(tt) if tt.elems.len() == 2 => tt.elems[0],
                    _ => ok_t,
                };
                self.try_ok_hint = Some(inner_ok);
            }
            if method == "into_iter"
                && args.is_empty()
                && ty_args.is_empty()
                && self.try_ok_hint.is_none()
                && let Some(ok_t) = incoming_try_ok
                && matches!(
                    &receiver.kind,
                    ExprKind::Try(inner)
                        if matches!(
                            &inner.kind,
                            ExprKind::MethodCall { method: pm, ty_args: pta, .. }
                                if pm == "parse_terminated" && pta.is_empty()
                        )
                )
            {
                self.try_ok_hint = Some(ok_t);
            }
            let prev_ep_recv = if matches!(method, "with_span" | "with_taken")
                && args.is_empty()
                && self.nom_parser_ie.is_some()
                && let Some((pm, pte, psub)) = self.expected_partial_ty.clone()
                && let TypeExprKind::Tuple(pts) = pte.kind
                && pts.len() == 2
            {
                Some(self.expected_partial_ty.replace((pm, pts[0].clone(), psub)))
            } else {
                None
            };
            let mut recv_exp = recv_exp;
            if recv_exp.is_none()
                && let Some((nom_i, nom_e)) = self.nom_parser_ie
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args: rta,
                } = &receiver.kind
                && parent_ty_args.is_empty()
                && rta.is_empty()
                && let Some(last_seg) = segs.last().map(String::as_str)
                && matches!(last_seg, "any" | "fail")
                && let Some(gfn) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                && self.sema.generic_fns[gfn.0 as usize].decl.params.len() == 1
                && let Some(out_ty) = if last_seg == "any" {
                    self.sema.resolve_assoc_type(nom_i, None, "Token")
                } else {
                    self.try_ok_hint
                }
                && let Some(rgid) = self.sema.core_result_gid()
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(out_ty), MonoArg::Type(nom_e)],
                    span,
                )
            {
                let mut_i = self.sema.types.intern_ref(true, nom_i);
                recv_exp = Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: vec![mut_i],
                    ret: res_ty,
                    is_c_abi: false,
                    is_variadic: false,
                }));
            }
            if self.nom_parser_ie.is_some()
                && method == "map"
                && args.len() == 1
                && matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: rm, args: ra, .. }
                        if matches!(rm.as_str(), "with_span" | "with_taken") && ra.is_empty()
                )
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && let PatKind::Tuple { elems: pel, .. } = &cparams[0].pat.kind
                && pel.len() == 2
                && let PatKind::Ident {
                    name: val_name,
                    subpat: None,
                    ..
                } = &pel[0].kind
            {
                let inner_ok = self.scan_expr_for_var_hint(val_name, cbody).or_else(|| {
                    let ok_t = incoming_try_ok?;
                    self.unwrap_var_use(cbody, val_name, ok_t)
                });
                if let Some(vt) = inner_ok
                    && !self.sema.types.is_unsized(vt)
                {
                    self.try_ok_hint = Some(vt);
                }
            } else if self.nom_parser_ie.is_some()
                && method == "verify"
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
                && let Some(pte) = &cparams[0].ty
                && let TypeExprKind::Ref { inner: p_in, .. } = &pte.kind
                && !super::ast_util::type_expr_has_infer(p_in)
                && let Ok(vt) = self.sema.resolve_type(p_in, self.mod_id, self.self_ty)
            {
                self.try_ok_hint = Some(vt);
            } else if self.nom_parser_ie.is_some()
                && matches!(method, "map" | "try_map")
                && args.len() == 1
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
                && let Some(pte) = &cparams[0].ty
                && !super::ast_util::type_expr_has_infer(pte)
                && let Ok(pt) = self.sema.resolve_type(pte, self.mod_id, self.self_ty)
            {
                self.try_ok_hint = Some(pt);
                if matches!(receiver.kind, ExprKind::Tuple(_)) {
                    self.split_tuple_try_ok = true;
                }
            } else if self.nom_parser_ie.is_some()
                && matches!(method, "map" | "try_map" | "and_then" | "take" | "value")
            {
                self.try_ok_hint = None;
            }
            if matches!(method, "map" | "try_map")
                && args.len() == 1
                && self.nom_parser_ie.is_some()
                && let ExprKind::Closure {
                    params: cparams, ..
                } = &args[0].kind
                && cparams.len() == 1
            {
                let mut unwrapped_recv = receiver;
                while let ExprKind::MethodCall {
                    receiver: ur,
                    method: um,
                    ..
                } = &unwrapped_recv.kind
                    && matches!(um.as_str(), "context" | "with_span" | "with_recognized")
                {
                    unwrapped_recv = ur;
                }
                if let ExprKind::Call {
                    callee: rcallee,
                    args: rargs,
                } = &unwrapped_recv.kind
                    && rargs.len() >= 2
                    && let ExprKind::Path { segs: rsegs, .. } = &rcallee.kind
                    && let Some(parser_arg_idx) = match rsegs.last().map(String::as_str) {
                        Some("repeat" | "separated") => Some(1usize),
                        Some("separated1") => Some(0usize),
                        _ => None,
                    }
                {
                    if matches!(
                        &cparams[0].pat.kind,
                        PatKind::Tuple { elems, rest_pos: None } if elems.is_empty()
                    ) {
                        self.try_ok_hint = Some(TY_UNIT);
                    } else if let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: vsegs,
                                args: vargs,
                            },
                        ..
                    }) = &cparams[0].ty
                        && vsegs.last().map(String::as_str) == Some("Vec")
                        && vargs.len() == 1
                        && matches!(
                            vargs[0],
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Infer,
                                ..
                            })
                        )
                    {
                        let saved_tok_inner = self.try_ok_hint.take();
                        let inner_p_ty =
                            self.quick_infer_expr_ty(&rargs[parser_arg_idx])
                                .or_else(|| {
                                    self.check_expr(&rargs[parser_arg_idx], None)
                                        .ok()
                                        .map(|h| h.ty)
                                });
                        self.try_ok_hint = saved_tok_inner;
                        if let Some(pty) = inner_p_ty {
                            let elem_out = match self.sema.types.get(pty) {
                                TypeKind::FnPtr(fp) => match self.sema.types.get(fp.ret) {
                                    TypeKind::Enum(et) => et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                        .map(|v| v.fields[0].ty),
                                    _ => None,
                                },
                                _ => self
                                    .sema
                                    .closures
                                    .get(&pty)
                                    .and_then(|c| match self.sema.types.get(c.ret) {
                                        TypeKind::Enum(et) => et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty),
                                        _ => None,
                                    })
                                    .or_else(|| {
                                        let (nom_i, nom_e) = self.nom_parser_ie?;
                                        self.resolve_winnow_parser_output(pty, nom_i, nom_e, 0)
                                    }),
                            };
                            if let Some(eo) = elem_out
                                && let Some(vgid) = self.sema.core_vec_gid()
                                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(eo)],
                                    span,
                                )
                            {
                                self.try_ok_hint = Some(vec_ty);
                            }
                        }
                    }
                }
            }
            if matches!(method, "parse" | "parse_complete")
                && args.len() == 1
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            {
                let outer_e = eff_expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or_else(|| self.nom_parser_ie.map(|(_, e)| e))
                    .or_else(|| {
                        (!self.is_inferring_ret)
                            .then(|| match self.sema.types.get(self.ret_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            })
                            .flatten()
                    });
                if let Some(pe_ty) = outer_e
                    && let Some((pe_gid, pe_margs)) =
                        self.sema.mono_type_origin.get(&pe_ty).cloned()
                {
                    let pe_name = self.sema.generic_types[pe_gid.0 as usize].name.clone();
                    if pe_name == "ParseError"
                        && pe_margs.len() == 2
                        && let MonoArg::Type(ctx_err_ty) = pe_margs[1]
                        && let pe_mod = self.sema.generic_types[pe_gid.0 as usize].mod_id
                        && let Some(&em_gid) =
                            self.sema.modules[pe_mod].generic_types.get("ErrMode")
                        && let Ok(em_ty) = self.sema.instantiate_generic_type_mono(
                            em_gid,
                            vec![MonoArg::Type(ctx_err_ty)],
                            span,
                        )
                    {
                        self.nom_parser_ie = Some((a0_ty, em_ty));
                    } else if pe_name == "Err"
                        && pe_margs.len() == 1
                        && let MonoArg::Type(inner_e) = pe_margs[0]
                    {
                        self.nom_parser_ie = Some((a0_ty, inner_e));
                    }
                }
                let parse_ok = eff_expected
                    .or_else(|| (!self.is_inferring_ret).then_some(self.ret_ty))
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .map(|ok_t| match self.sema.types.get(ok_t) {
                        TypeKind::Tuple(tt) if tt.elems.len() == 2 && tt.elems[0] == a0_ty => {
                            tt.elems[1]
                        }
                        _ => ok_t,
                    });
                if let Some(ok_t) = parse_ok
                    && let ExprKind::Call {
                        callee: rcallee,
                        args: rargs,
                    } = &receiver.kind
                    && let ExprKind::Path { segs: rsegs, .. } = &rcallee.kind
                    && (method == "parse_complete"
                        || (rargs.len() == 2
                            && matches!(rargs[1].kind, ExprKind::Closure { .. })
                            && rsegs.last().map(String::as_str) == Some("map"))
                        || matches!(
                            rsegs.last().map(String::as_str),
                            Some("alt" | "delimited" | "preceded" | "terminated")
                        ))
                {
                    self.try_ok_hint = Some(ok_t);
                }
            }
            if method == "parse_next"
                && args.len() == 1
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                && let TypeKind::Ref {
                    mutable: true,
                    inner: inp_ty,
                } = *self.sema.types.get(a0_ty)
            {
                let mut cur_e = self
                    .nom_parser_ie
                    .map(|(_, e)| e)
                    .or_else(|| {
                        (!self.is_inferring_ret)
                            .then(|| match self.sema.types.get(self.ret_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            })
                            .flatten()
                    })
                    .unwrap_or(TY_UNIT);
                if let Some((pe_gid, pe_margs)) = self.sema.mono_type_origin.get(&cur_e).cloned()
                    && self.sema.generic_types[pe_gid.0 as usize].name == "ParseError"
                    && pe_margs.len() == 2
                    && let MonoArg::Type(ctx_err_ty) = pe_margs[1]
                {
                    if let Some(sub_e) = self.sema.lookup_subst_type("E")
                        && sub_e != cur_e
                    {
                        cur_e = sub_e;
                    } else {
                        let pe_mod = self.sema.generic_types[pe_gid.0 as usize].mod_id;
                        if let Some(&em_gid) =
                            self.sema.modules[pe_mod].generic_types.get("ErrMode")
                            && let Ok(em_ty) = self.sema.instantiate_generic_type_mono(
                                em_gid,
                                vec![MonoArg::Type(ctx_err_ty)],
                                span,
                            )
                        {
                            cur_e = em_ty;
                        }
                    }
                }
                self.nom_parser_ie = Some((inp_ty, cur_e));
                let parse_next_ok = eff_expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or(self.try_ok_hint)
                    .or(prev_try_ok_recv)
                    .or(incoming_try_ok);
                if let Some(ok_t) = parse_next_ok {
                    let res_ty_opt = eff_expected
                        .filter(|&et| {
                            matches!(
                                self.sema.types.get(et),
                                TypeKind::Enum(e)
                                    if e.variants.iter().any(|v| v.name == "Ok" && v.fields.len() == 1)
                                        && e.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1)
                            )
                        })
                        .or_else(|| {
                            let rgid = self.sema.core_result_gid()?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(ok_t), MonoArg::Type(cur_e)],
                                    span,
                                )
                                .ok()
                        });
                    if recv_exp.is_none()
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args: rta,
                        } = &receiver.kind
                        && parent_ty_args.is_empty()
                        && rta.is_empty()
                        && self
                            .sema
                            .resolve_generic_fn_path(segs, self.mod_id)
                            .is_some()
                        && let Some(res_ty) = res_ty_opt
                    {
                        recv_exp = Some(self.sema.types.intern_fn_ptr(FnPtrType {
                            params: vec![a0_ty],
                            ret: res_ty,
                            is_c_abi: false,
                            is_variadic: false,
                        }));
                    }
                    self.try_ok_hint = Some(ok_t);
                    if matches!(receiver.kind, ExprKind::Tuple(_)) {
                        self.split_tuple_try_ok = true;
                    }
                    if let ExprKind::Call {
                        callee: rcallee,
                        args: rargs,
                    } = &receiver.kind
                        && let ExprKind::Path { segs: rsegs, .. } = &rcallee.kind
                        && rsegs.last().map(String::as_str) == Some("trace")
                        && rargs.len() == 2
                        && matches!(rargs[1].kind, ExprKind::Closure { .. })
                        && let Some(res_ty) = res_ty_opt
                    {
                        self.expected_closure_sig = Some((vec![a0_ty], Some(res_ty)));
                    }
                }
            }
            if method == "collect" {
                self.provisional_result_ok = None;
            } else if method == "void" && args.is_empty() && self.nom_parser_ie.is_some() {
                self.try_ok_hint = Some(TY_UNIT);
            } else if method == "parse2"
                && args.len() == 1
                && recv_exp.is_none()
                && let ExprKind::Path {
                    parent_ty_args: rpta,
                    ..
                } = &receiver.kind
                && rpta.iter().any(|ga| {
                    matches!(ga, GenericArg::Type(t) if super::ast_util::type_expr_has_infer(t))
                })
                && let Some(exp_ty) = eff_expected
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
            {
                self.try_ok_hint = Some(ok_v.fields[0].ty);
            } else if method == "ok" && args.is_empty() && recv_exp.is_none() {
                let ok_hint = self.try_ok_hint.or(prev_try_ok_recv).or_else(|| {
                    eff_expected.and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| {
                                matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                            })
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                });
                if let Some(ok_t) = ok_hint {
                    self.try_ok_hint = Some(ok_t);
                }
            } else if method == "transpose"
                && args.is_empty()
                && recv_exp.is_none()
                && let Some(ok_t) = prev_try_ok_recv
            {
                let unwrapped = if let TypeKind::Enum(inner_et) = self.sema.types.get(ok_t)
                    && let Some(some_v) = inner_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                {
                    some_v.fields[0].ty
                } else {
                    ok_t
                };
                self.provisional_result_ok = Some(unwrapped);
            }
            // Propagate closure parameter hints from trait/inherent impls of a generic
            // tuple-struct wrapper receiver, e.g. `VisitPlacesWith(|src, _| { ... }).visit_rvalue(...)`.
            if self.expected_closure_sig.is_none()
                && recv_exp.is_none()
                && let ExprKind::Call {
                    callee: rcallee,
                    args: rargs,
                } = &receiver.kind
                && rargs.len() == 1
                && let ExprKind::Closure {
                    params: rcparams, ..
                } = &rargs[0].kind
                && rcparams
                    .iter()
                    .any(|cp| cp.ty.as_ref().is_none_or(super::type_expr_has_infer))
                && let ExprKind::Path {
                    segs: rsegs,
                    parent_ty_args: rpta,
                    ty_args: rta,
                } = &rcallee.kind
                && rpta.is_empty()
                && rta.is_empty()
                && let Some(raw_sgid) = self.sema.resolve_generic_type_path(rsegs, self.mod_id)
            {
                let sgid = self.unwrap_generic_type_alias(raw_sgid);
                let is_1param_tuple_struct = {
                    let tpl = &self.sema.generic_types[sgid.0 as usize];
                    tpl.generics.len() == 1
                        && matches!(
                            &tpl.kind,
                            crate::rust::sema::generics::GenericTypeKind::Struct(sd)
                                if matches!(&sd.kind, StructKind::Tuple(fs) if fs.len() == 1)
                        )
                };
                if is_1param_tuple_struct {
                    self.sema.sync_trait_impl_index();
                    let mut found_csig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                    for ti_idx in 0..self.sema.trait_impls.len() {
                        let (tid, ti_mod, fb_opt) = {
                            let ti = &self.sema.trait_impls[ti_idx];
                            let Some(tid) = ti.trait_id else {
                                continue;
                            };
                            let TypeExprKind::Path {
                                segs: tsegs,
                                args: targs,
                            } = &ti.block.target.kind
                            else {
                                continue;
                            };
                            if targs.len() != 1 {
                                continue;
                            }
                            if self
                                .sema
                                .resolve_generic_type_path(tsegs, ti.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                                != Some(sgid)
                            {
                                continue;
                            }
                            let tr = &self.sema.traits[tid.0 as usize];
                            let has_method = tr
                                .decl
                                .items
                                .iter()
                                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                                || ti.block.items.iter().any(
                                    |it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method),
                                );
                            if !has_method {
                                continue;
                            }
                            let GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: fsegs,
                                        args: fargs,
                                    },
                                ..
                            }) = &targs[0]
                            else {
                                continue;
                            };
                            if fsegs.len() != 1 || !fargs.is_empty() {
                                continue;
                            }
                            let fb_opt = ti.block.generics.iter().find_map(|gp| match gp {
                                GenericParam::Type {
                                    name,
                                    fn_bound: Some(fb),
                                    ..
                                } if name == &fsegs[0] => Some(fb.clone()),
                                _ => None,
                            });
                            (tid, ti.mod_id, fb_opt)
                        };
                        let _ = tid;
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        if fb.params.len() != rcparams.len() {
                            continue;
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        let mut ps = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for pte in &fb.params {
                            if let Ok(pt) = self.sema.resolve_type(pte, ti_mod, None) {
                                ps.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let ret_opt = if ok {
                            match &fb.ret {
                                Some(rte) => self.sema.resolve_type(rte, ti_mod, None).ok(),
                                None => Some(TY_UNIT),
                            }
                        } else {
                            None
                        };
                        self.sema.subst_stack = saved_subst;
                        if ok {
                            found_csig = Some((ps, ret_opt));
                            break;
                        }
                    }
                    if let Some(csig) = found_csig {
                        self.expected_closure_sig = Some(csig);
                        let harg_res = self.check_expr(&rargs[0], None);
                        self.expected_closure_sig = prev_csig_recv;
                        let direct_res = harg_res.and_then(|harg| {
                            let inst_ty = self.sema.instantiate_generic_type_mono(
                                sgid,
                                vec![MonoArg::Type(harg.ty)],
                                receiver.span,
                            )?;
                            Ok(HirExpr {
                                kind: HirExprKind::StructInit {
                                    fields: vec![(0, harg)],
                                },
                                ty: inst_ty,
                                span: receiver.span,
                            })
                        });
                        self.provisional_result_ok = saved_prok_recv;
                        self.provisional_result_err = prev_prov_err_recv;
                        self.try_ok_hint = prev_try_ok_recv;
                        self.try_err_hint = prev_try_err_recv;
                        self.arg_future_output = saved_rfo_recv;
                        self.nom_parser_ie = prev_nom_ie_recv;
                        self.split_tuple_try_ok = prev_split_tup_tok;
                        if let Some(prev_ep) = prev_ep_recv {
                            self.expected_partial_ty = prev_ep;
                        }
                        direct_res?
                    } else {
                        let res = self.check_expr(receiver, recv_exp);
                        self.provisional_result_ok = saved_prok_recv;
                        self.provisional_result_err = prev_prov_err_recv;
                        self.expected_closure_sig = prev_csig_recv;
                        self.try_ok_hint = prev_try_ok_recv;
                        self.try_err_hint = prev_try_err_recv;
                        self.arg_future_output = saved_rfo_recv;
                        self.nom_parser_ie = prev_nom_ie_recv;
                        self.split_tuple_try_ok = prev_split_tup_tok;
                        if let Some(prev_ep) = prev_ep_recv {
                            self.expected_partial_ty = prev_ep;
                        }
                        res?
                    }
                } else {
                    let res = self.check_expr(receiver, recv_exp);
                    self.provisional_result_ok = saved_prok_recv;
                    self.provisional_result_err = prev_prov_err_recv;
                    self.expected_closure_sig = prev_csig_recv;
                    self.try_ok_hint = prev_try_ok_recv;
                    self.try_err_hint = prev_try_err_recv;
                    self.arg_future_output = saved_rfo_recv;
                    self.nom_parser_ie = prev_nom_ie_recv;
                    self.split_tuple_try_ok = prev_split_tup_tok;
                    if let Some(prev_ep) = prev_ep_recv {
                        self.expected_partial_ty = prev_ep;
                    }
                    res?
                }
            } else {
                let res = self.check_expr(receiver, recv_exp);
                self.provisional_result_ok = saved_prok_recv;
                self.provisional_result_err = prev_prov_err_recv;
                self.expected_closure_sig = prev_csig_recv;
                self.try_ok_hint = prev_try_ok_recv;
                self.try_err_hint = prev_try_err_recv;
                self.arg_future_output = saved_rfo_recv;
                self.nom_parser_ie = prev_nom_ie_recv;
                self.split_tuple_try_ok = prev_split_tup_tok;
                if let Some(prev_ep) = prev_ep_recv {
                    self.expected_partial_ty = prev_ep;
                }
                res?
            }
        };
        if self.hir_place_has_immut_deref_or_index(&hrecv)
            && expr_is_pure_place_ast(receiver)
            && self.hir_place_is_mutable(&hrecv)
            && self.method_needs_mut_self(hrecv.ty, method)
        {
            hrecv = self.check_mut_place_expr(receiver)?;
        } else if let ExprKind::Index { base, index } = &receiver.kind
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &index.kind
            && let TypeKind::Ref {
                mutable: false,
                inner,
            } = self.sema.types.get(hrecv.ty).clone()
            && self.method_needs_mut_self(hrecv.ty, method)
        {
            if let HirExprKind::Slice { base: hbase, .. } = &hrecv.kind
                && matches!(
                    self.sema.types.get(hbase.ty),
                    TypeKind::Ref { mutable: true, .. }
                )
            {
                hrecv.ty = self.sema.types.intern_ref(true, inner);
            } else if !matches!(
                &hrecv.kind,
                HirExprKind::Slice { base: hbase, .. }
                    if matches!(
                        self.sema.types.get(hbase.ty),
                        TypeKind::Ref { mutable: false, .. }
                    ) && !self.hir_place_has_immut_deref_or_index(hbase)
            ) {
                hrecv = self.check_slice_expr(
                    base,
                    start.as_deref(),
                    end.as_deref(),
                    *inclusive,
                    true,
                    None,
                    receiver.span,
                )?;
            }
        }
        let prev_try_ok_after_recv = self.try_ok_hint;
        let prev_try_err_after_recv = self.try_err_hint;
        if incoming_try_ok.is_some()
            && (matches!(
                method,
                "map"
                    | "try_map"
                    | "and_then"
                    | "context"
                    | "verify"
                    | "then"
                    | "try_into"
                    | "parse"
                    | "try_collect"
                    | "value"
            ) || (eff_expected.is_none() && self.try_ok_hint.is_none()))
        {
            self.try_ok_hint = incoming_try_ok;
        }
        self.try_err_hint = incoming_try_err;
        let eff_expected = if eff_expected.is_none()
            && method == "parse"
            && ty_args.is_empty()
            && let Some(ok_t) = incoming_try_ok
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(TY_UNIT)],
                    span,
                )
                .ok()
        } else if eff_expected.is_none()
            && matches!(
                method,
                "first_chunk"
                    | "last_chunk"
                    | "first_chunk_mut"
                    | "last_chunk_mut"
                    | "split_first_chunk"
                    | "split_first_chunk_mut"
                    | "split_last_chunk"
                    | "split_last_chunk_mut"
            )
            && ty_args.is_empty()
            && let Some(ok_t) = incoming_try_ok
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            self.sema
                .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_t)], span)
                .ok()
        } else if eff_expected.is_none()
            && method == "map_err"
            && args.len() == 1
            && let Some(err_t) = incoming_try_err
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: a_targs,
            } = &args[0].kind
            && parent_ty_args.is_empty()
            && a_targs.is_empty()
            && (if segs.len() >= 2 {
                self.sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    .is_some_and(|arg_gid| {
                        self.sema
                            .mono_type_origin
                            .get(&err_t)
                            .is_some_and(|(eg, _)| *eg == self.unwrap_generic_type_alias(arg_gid))
                    })
                    || (matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        && self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                            .is_some())
            } else {
                segs.len() == 1
                    && self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        .is_some_and(|(arg_gid, _)| {
                            self.sema
                                .mono_type_origin
                                .get(&err_t)
                                .is_some_and(|(eg, _)| {
                                    *eg == self.unwrap_generic_type_alias(arg_gid)
                                })
                        })
            })
            && let TypeKind::Enum(et) = self.sema.types.get(hrecv.ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(err_t)],
                    span,
                )
                .ok()
        } else if eff_expected.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(ok_t) = incoming_try_ok
            && let ExprKind::Closure { body: cbody, .. } = &args[0].kind
            && {
                let mut tail = cbody.as_ref();
                while let ExprKind::Block { block, .. } = &tail.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail = t;
                    } else {
                        break;
                    }
                }
                matches!(
                    &tail.kind,
                    ExprKind::MethodCall { method: cm, args: ca, ty_args: cta, .. }
                        if cm == "into" && ca.is_empty() && cta.is_empty()
                ) || expr_needs_inference_hint(tail)
                    || super::ast_util::expr_has_untyped_num_lit(tail)
            }
            && let TypeKind::Enum(et) = self.sema.types.get(hrecv.ty).clone()
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_t), MonoArg::Type(err_v.fields[0].ty)],
                    span,
                )
                .ok()
        } else {
            eff_expected
        };
        let prev_csig_call = self.expected_closure_sig.clone();
        if self.expected_closure_sig.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = eff_expected
        {
            if let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
                && self.sema.generic_types[egid.0 as usize].name == "Map"
                && let Some(MonoArg::Type(fn_ty)) = emargs.get(1)
                && let TypeKind::FnPtr(fp) = self.sema.types.get(*fn_ty).clone()
            {
                self.expected_closure_sig = Some((fp.params, Some(fp.ret)));
            } else if let TypeKind::DynTrait(dt) = self.sema.types.get(exp_ty).clone()
                && dt.name == "Future"
                && let Some(&(_, out_ty)) = dt.assoc_bindings.iter().find(|(k, _)| k == "Output")
            {
                self.expected_closure_sig = Some((Vec::new(), Some(out_ty)));
            }
        }
        let saved_prok_map_err = self.provisional_result_ok;
        if method == "map_err" {
            self.provisional_result_ok = None;
        }
        let call_res = self.check_method_call_on_hir(
            hrecv,
            receiver.span,
            method,
            ty_args,
            args,
            eff_expected,
            span,
            0,
        );
        self.provisional_result_ok = saved_prok_map_err;
        self.expected_closure_sig = prev_csig_call;
        self.try_ok_hint = incoming_try_ok;
        self.try_err_hint = prev_try_err_after_recv;
        let _ = prev_try_ok_after_recv;
        call_res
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
        let mut map_recv_try_ok: Option<TypeId> = None;
        let mut recv_exp = if is_untyped_num_lit(receiver) || is_untyped_int_expr(receiver) {
            if matches!(
                method,
                "min"
                    | "max"
                    | "clamp"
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
            && method == "into_inner"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && !self.sema.types.is_unsized(exp_ty)
            && let ExprKind::MethodCall {
                receiver: inner_recv,
                ..
            } = &receiver.kind
            && let Some(inner_rty_raw) = self.quick_infer_expr_ty(inner_recv)
        {
            let inner_rty = self
                .sema
                .types
                .deref_inner(inner_rty_raw)
                .unwrap_or(inner_rty_raw);
            if let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&inner_rty).cloned()
                && rmargs.len() == 1
                && matches!(rmargs[0], MonoArg::Type(_))
                && let Some((_, imp, fdecl, _)) = self
                    .sema
                    .find_generic_impl_for_type_template(rgid, "into_inner")
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && rsegs.len() == 1
                && rargs.is_empty()
                && imp
                    .block
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type { name: gn, .. } if gn == &rsegs[0]))
                && let Ok(cand) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(exp_ty)],
                    receiver.span,
                )
            {
                recv_exp = Some(cand);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Path {
                segs: v_segs,
                parent_ty_args: v_pta,
                ty_args: v_ta,
            } = &args[0].kind
            && v_pta.is_empty()
            && v_ta.is_empty()
            && let ExprKind::MethodCall {
                receiver: inner_recv,
                method: inner_m,
                args: inner_args,
                ..
            } = &receiver.kind
            && matches!(inner_m.as_str(), "map" | "and_then" | "or_else")
            && let Some(ir_ty) = self.quick_infer_expr_ty(inner_recv)
        {
            let opt_gid = self.sema.core_option_gid();
            let res_gid = self.sema.core_result_gid();
            let ir_origin = self.sema.mono_type_origin.get(&ir_ty).cloned();
            let ir_ok_ty = ir_origin.as_ref().and_then(|(rgid, rmargs)| {
                if Some(*rgid) == opt_gid || Some(*rgid) == res_gid {
                    match rmargs.first() {
                        Some(&MonoArg::Type(t)) => Some(t),
                        _ => None,
                    }
                } else {
                    None
                }
            });
            let v_arg_ty_opt: Option<TypeId> = if let Some((enum_ty, v_idx)) = self
                .sema
                .resolve_enum_variant_path(v_segs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
                && let Some(var) = et.variants.get(v_idx)
                && var.fields.len() == 1
            {
                Some(var.fields[0].ty)
            } else if let Some((egid, v_idx)) = self
                .sema
                .resolve_generic_enum_variant_path(v_segs, self.mod_id)
            {
                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                let v_f0_te = if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) =
                    &tpl.kind
                    && let Some(vdecl) = ed.variants.get(v_idx)
                    && let StructKind::Tuple(tfs) = &vdecl.kind
                    && tfs.len() == 1
                {
                    Some(tfs[0].ty.clone())
                } else {
                    None
                };
                v_f0_te.and_then(|f0_te| {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    if let Some(exp) = expected
                        && let Some((eg, em)) = self.sema.mono_type_origin.get(&exp).cloned()
                        && (Some(eg) == opt_gid || Some(eg) == res_gid)
                        && let Some(&MonoArg::Type(exp_ok)) = em.first()
                        && let Some((evg, evm)) = self.sema.mono_type_origin.get(&exp_ok).cloned()
                        && self.unwrap_generic_type_alias(evg)
                            == self.unwrap_generic_type_alias(egid)
                    {
                        for (gp, ma) in tpl.generics.iter().zip(evm.iter()) {
                            if let (GenericParam::Type { name, .. }, MonoArg::Type(t)) = (gp, ma) {
                                inf_t.insert(name.clone(), *t);
                            }
                        }
                    }
                    if let Some(ir_ok) = ir_ok_ty {
                        if inner_m == "or_else" {
                            self.sema.unify_type_expr(
                                &f0_te,
                                ir_ok,
                                &tpl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                        if inner_m == "map"
                            && inner_args.len() == 1
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &inner_args[0].kind
                            && cparams.len() == 1
                            && let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[0].pat.kind
                            && let TypeExprKind::Tuple(v_elems) = &f0_te.kind
                            && let ExprKind::Tuple(c_elems) = &cbody.kind
                            && v_elems.len() == c_elems.len()
                        {
                            for (ve, ce) in v_elems.iter().zip(c_elems.iter()) {
                                if super::is_var_path(ce, pname) {
                                    self.sema.unify_type_expr(
                                        ve,
                                        ir_ok,
                                        &tpl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                    self.try_resolve_under(&f0_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                })
            } else {
                None
            };
            if let (Some(v_arg_ty), Some((rgid, rmargs))) = (v_arg_ty_opt, ir_origin) {
                if Some(rgid) == opt_gid
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(v_arg_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(ot);
                } else if Some(rgid) == res_gid
                    && let Some(&MonoArg::Type(err_ty)) = rmargs.get(1)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(v_arg_ty), MonoArg::Type(err_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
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
            && matches!(
                method,
                "context" | "with_context" | "map_err" | "or_raise" | "or_error"
            )
            && (matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, ty_args: rta, .. }
                    if matches!(rm.as_str(), "parse" | "try_into")
                        && rargs.is_empty()
                        && rta.is_empty()
            ) || matches!(
                &receiver.kind,
                ExprKind::Call { callee, .. }
                    if matches!(
                        &callee.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                            if segs.len() >= 2
                                && parent_ty_args.is_empty()
                                && cta.is_empty()
                                && self.sema.resolve_trait_path(&segs[..segs.len() - 1], self.mod_id).is_some()
                    )
            ))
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
            if let Some(ok_t) = ok_ty {
                self.try_ok_hint = Some(ok_t);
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
            && matches!(method, "copied" | "cloned")
            && args.is_empty()
            && ty_args.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, ty_args: rta, .. }
                    if matches!(rm.as_str(), "first_chunk" | "last_chunk")
                        && rargs.is_empty()
                        && rta.is_empty()
            )
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let elem_ty = self.try_ok_hint.or_else(|| {
                expected.and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
            });
            if let Some(et) = elem_ty
                && let ref_et = self.sema.types.intern_ref(false, et)
                && let Ok(opt_ref_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(ref_et)],
                    span,
                )
            {
                recv_exp = Some(opt_ref_ty);
            }
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && ty_args.is_empty()
            && is_bare_none_path(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let item_ty_opt = expected
                .and_then(|exp_ty| {
                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                    self.sema.resolve_assoc_type(exp_ty, Some(it_tid), "Item")
                })
                .or(self.rpit_iter_item);
            if let Some(item_ty) = item_ty_opt
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(item_ty)],
                    span,
                )
            {
                recv_exp = Some(opt_ty);
            }
        }
        if recv_exp.is_none()
            && (!args.is_empty() || expected.is_some())
            && let ExprKind::StructLit {
                path,
                ty_args: sty_args,
                fields,
                ..
            } = &receiver.kind
            && sty_args.is_empty()
            && let Some(raw_gid) = self.sema.resolve_generic_type_path(path, self.mod_id)
        {
            let sgid = self.unwrap_generic_type_alias(raw_gid);
            let tpl = self.sema.generic_types[sgid.0 as usize].clone();
            if let GenericTypeKind::Struct(sd) = &tpl.kind
                && let StructKind::Named(sfields) = &sd.kind
            {
                let mut inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                for (fname, fexpr) in fields {
                    if let Some(sf) = sfields.iter().find(|f| f.name == *fname)
                        && let Some(fty) = self.quick_infer_expr_ty(fexpr)
                    {
                        self.sema.unify_type_expr(
                            &sf.ty,
                            fty,
                            &tpl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
                let missing_gp = tpl.generics.iter().any(|gp| match gp {
                    GenericParam::Type { name, .. } => !inf_t.contains_key(name),
                    GenericParam::Const { name, .. } => !inf_c.contains_key(name),
                });
                if missing_gp {
                    let arg_tys: Vec<Option<TypeId>> =
                        args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                    let gim_len = self.sema.generic_impls.len();
                    for gi_idx in 0..gim_len {
                        let (gi_mod, gi_gens, gi_target, gi_fdecl) = {
                            let gi = &self.sema.generic_impls[gi_idx];
                            let TypeExprKind::Path { segs, .. } = &gi.block.target.kind else {
                                continue;
                            };
                            if !self
                                .sema
                                .resolve_generic_type_path(segs, gi.mod_id)
                                .is_some_and(|g| self.unwrap_generic_type_alias(g) == sgid)
                            {
                                continue;
                            }
                            let Some(fd) = gi.block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::Fn(f) if f.name == method => Some(f.clone()),
                                _ => None,
                            }) else {
                                continue;
                            };
                            (
                                gi.mod_id,
                                gi.block.generics.clone(),
                                gi.block.target.clone(),
                                fd,
                            )
                        };
                        let param_tes: Vec<&TypeExpr> = gi_fdecl
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        if param_tes.len() != arg_tys.len() {
                            continue;
                        }
                        let mut imp_t: BTreeMap<String, TypeId> = BTreeMap::new();
                        let mut imp_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                        if let TypeExprKind::Path { args: targs, .. } = &gi_target.kind {
                            for (ga, gp) in targs.iter().zip(tpl.generics.iter()) {
                                if let (GenericArg::Type(ate), GenericParam::Type { name, .. }) =
                                    (ga, gp)
                                    && let Some(&known_t) = inf_t.get(name)
                                {
                                    self.sema.unify_type_expr(
                                        ate, known_t, &gi_gens, &mut imp_t, &mut imp_c, gi_mod,
                                        None,
                                    );
                                }
                            }
                        }
                        for (pte, at_opt) in param_tes.iter().zip(arg_tys.iter()) {
                            if let Some(at) = *at_opt {
                                self.sema.unify_type_expr(
                                    pte, at, &gi_gens, &mut imp_t, &mut imp_c, gi_mod, None,
                                );
                            }
                        }
                        if let Some(exp_ty) = expected
                            && let Some(ref ret_te) = gi_fdecl.ret
                        {
                            let ret_replaced =
                                super::ast_util::replace_self_type_expr(ret_te, &gi_target);
                            self.sema.unify_type_expr(
                                &ret_replaced,
                                exp_ty,
                                &gi_gens,
                                &mut imp_t,
                                &mut imp_c,
                                gi_mod,
                                None,
                            );
                        }
                        if let Some(resolved_recv) =
                            self.try_resolve_under(&gi_target, gi_mod, None, None, &imp_t, &imp_c)
                        {
                            recv_exp = Some(resolved_recv);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
        {
            if is_bare_none_path(receiver)
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp_ty)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
            {
                recv_exp = Some(exp_ty);
            } else if let Some((pgid, _)) = self.sema.mono_type_origin.get(&exp_ty)
                && self.sema.generic_types[pgid.0 as usize].name == "Poll"
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                && let Some(rv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ready" && v.fields.len() == 1)
                && (super::ast_util::expr_needs_inference_hint(receiver)
                    || (matches!(
                        receiver.kind,
                        ExprKind::Match { .. } | ExprKind::If { .. } | ExprKind::IfLet { .. }
                    ) && !super::ast_util::expr_mentions_ident(receiver, "Pending")
                        && !super::ast_util::expr_mentions_ident(receiver, "Ready"))
                    || matches!(
                        &receiver.kind,
                        ExprKind::Call { callee, args: cargs }
                            if cargs.len() == 1 && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                                    if parent_ty_args.is_empty()
                                        && cta.is_empty()
                                        && segs.last().is_some_and(|s| matches!(s.as_str(), "Ok" | "Err" | "Some"))
                            )
                    ))
            {
                recv_exp = Some(rv.fields[0].ty);
            } else if matches!(
                self.sema.types.get(exp_ty),
                TypeKind::Enum(et) if et.name == "SocketAddr"
            ) && let ExprKind::Tuple(ts) = &receiver.kind
                && ts.len() == 2
                && let ExprKind::Array(es) = &ts[0].kind
                && es.iter().all(is_untyped_int_expr)
                && (is_untyped_int_expr(&ts[1]) || self.quick_infer_expr_ty(&ts[1]) == Some(TY_U16))
            {
                if es.len() == 4 {
                    let arr = self.sema.types.intern_array(TY_U8, 4);
                    recv_exp = Some(self.sema.types.intern_tuple(vec![arr, TY_U16]));
                } else if es.len() == 8 {
                    let arr = self.sema.types.intern_array(TY_U16, 8);
                    recv_exp = Some(self.sema.types.intern_tuple(vec![arr, TY_U16]));
                }
            } else if let Some(bin) = self
                .sema
                .box_inner_ty(exp_ty)
                .or_else(|| self.sema.rc_inner_ty(exp_ty))
                && !self.sema.types.is_unsized(bin)
                && (expr_needs_inference_hint(receiver)
                    || self.expr_has_unbound_generic_ret(receiver))
            {
                recv_exp = Some(bin);
            } else if let Some(elem) = self.sema.vec_elem_ty(exp_ty).or_else(|| {
                let bin = self
                    .sema
                    .box_inner_ty(exp_ty)
                    .or_else(|| self.sema.rc_inner_ty(exp_ty))?;
                match *self.sema.types.get(bin) {
                    TypeKind::Slice(e) => Some(e),
                    _ => None,
                }
            }) && !self.sema.types.is_unsized(elem)
                && let ExprKind::MethodCall {
                    receiver: arr_recv,
                    method: rm,
                    args: rargs,
                    ..
                } = &receiver.kind
                && rm == "map"
                && rargs.len() == 1
            {
                let arr_len = match &arr_recv.kind {
                    ExprKind::Array(es) => Some(es.len() as u64),
                    ExprKind::ArrayRepeat { count, .. } => self
                        .sema
                        .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                        .ok()
                        .and_then(|(cv, _)| cv.as_i128())
                        .filter(|&n| n >= 0)
                        .map(|n| n as u64),
                    _ => None,
                };
                if let Some(n) = arr_len {
                    recv_exp = Some(self.sema.types.intern_array(elem, n));
                }
            }
        }
        if recv_exp.is_none()
            && method == "to_socket_addrs"
            && args.is_empty()
            && ty_args.is_empty()
            && let ExprKind::Tuple(es) = &receiver.kind
            && es.len() == 2
            && is_untyped_int_expr(&es[1])
            && let Some(t0) = self.quick_infer_expr_ty(&es[0])
        {
            recv_exp = Some(self.sema.types.intern_tuple(vec![t0, TY_U16]));
        }
        if recv_exp.is_none()
            && matches!(method, "as_deref" | "as_deref_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && Some(rgid) == self.sema.core_result_gid()
            && rmargs.len() == 2
            && let MonoArg::Type(e_ty) = rmargs[1]
            && let ExprKind::Call {
                callee: rc,
                args: ra,
            } = &receiver.kind
            && ra.len() == 1
            && let ExprKind::Path {
                segs: rsegs,
                parent_ty_args: rpa,
                ty_args: rta,
            } = &rc.kind
            && rpa.is_empty()
            && rta.is_empty()
            && rsegs.last().map(String::as_str) == Some("Ok")
            && let Some(v_ty) = self.quick_infer_expr_ty(&ra[0])
            && let err_inner = self.sema.types.deref_inner(e_ty).unwrap_or(e_ty)
            && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(v_ty), MonoArg::Type(err_inner)],
                receiver.span,
            )
        {
            recv_exp = Some(res_ty);
        }
        let into_recv_info: Option<(GenericTypeId, Option<(usize, &Expr)>)> = match &receiver.kind {
            ExprKind::Call {
                callee,
                args: cargs,
            } => match &callee.kind {
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args: cty_args,
                } if parent_ty_args.is_empty() && cty_args.is_empty() => {
                    if segs.len() >= 2
                        && self.expr_has_unbound_generic_ret(receiver)
                        && let Some(raw_gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        Some((self.unwrap_generic_type_alias(raw_gid), None))
                    } else if let Some((egid, vidx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                    {
                        Some((
                            self.unwrap_generic_type_alias(egid),
                            (cargs.len() == 1).then_some((vidx, &cargs[0])),
                        ))
                    } else {
                        self.sema
                            .resolve_generic_type_path(segs, self.mod_id)
                            .map(|raw_gid| (self.unwrap_generic_type_alias(raw_gid), None))
                    }
                }
                _ => None,
            },
            ExprKind::Path {
                segs,
                parent_ty_args,
                ..
            } if segs.len() >= 2 && parent_ty_args.is_empty() => self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                .map(|g| (self.unwrap_generic_type_alias(g), None)),
            ExprKind::StructLit {
                path, ty_args: sta, ..
            } if sta.is_empty() => self
                .sema
                .resolve_generic_enum_variant_path(path, self.mod_id)
                .map(|(egid, _)| (self.unwrap_generic_type_alias(egid), None))
                .or_else(|| {
                    self.sema
                        .resolve_generic_type_path(path, self.mod_id)
                        .map(|g| (self.unwrap_generic_type_alias(g), None))
                }),
            _ => None,
        };
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((recv_gid, variant_arg)) = into_recv_info
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            let variant_arg_ty =
                variant_arg.and_then(|(vidx, a)| self.quick_infer_expr_ty(a).map(|t| (vidx, t)));
            self.sema.sync_trait_impl_index();
            let from_impls = self
                .sema
                .trait_impls_by_trait
                .get(&from_tid)
                .cloned()
                .unwrap_or_default();
            for imp_idx in from_impls {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && self
                            .sema
                            .mono_type_origin
                            .get(&from_ty)
                            .is_some_and(|(og, _)| *og == recv_gid)
                    {
                        let variant_ok = match variant_arg_ty {
                            Some((vidx, aty)) => match self.sema.types.get(from_ty) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .get(vidx)
                                    .and_then(|v| v.fields.first())
                                    .is_none_or(|f| f.ty == aty),
                                _ => true,
                            },
                            None => true,
                        };
                        if variant_ok {
                            recv_exp = Some(from_ty);
                            break;
                        }
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Tuple(es) = &receiver.kind
            && !es.is_empty()
            && es
                .iter()
                .any(|e| is_untyped_int_expr(e) || super::ast_util::is_untyped_float_expr(e))
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            // Infer tuple element types for `(v, 0.0).into()` from unique `impl From<(T, f32)> for Target`.
            self.sema.sync_trait_impl_index();
            let cands = self.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched: Option<TypeId> = None;
            let mut multi = false;
            for imp_idx in cands {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && let TypeKind::Tuple(tt) = self.sema.types.get(from_ty).clone()
                        && tt.elems.len() == es.len()
                    {
                        let mut compat = true;
                        for (e, &et) in es.iter().zip(tt.elems.iter()) {
                            if is_untyped_int_expr(e) {
                                if !self.sema.types.is_int(et) {
                                    compat = false;
                                    break;
                                }
                            } else if super::ast_util::is_untyped_float_expr(e) {
                                if !self.sema.types.is_float(et) {
                                    compat = false;
                                    break;
                                }
                            } else if let Some(qt) = self.quick_infer_expr_ty(e)
                                && qt != et
                            {
                                compat = false;
                                break;
                            }
                        }
                        if compat {
                            if matched.is_some_and(|m| m != from_ty) {
                                multi = true;
                                break;
                            }
                            matched = Some(from_ty);
                        }
                    }
                }
            }
            if !multi && matched.is_some() {
                recv_exp = matched;
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &receiver.kind
            && cargs.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: cta,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && cta.is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && let Some(err_ty) = self.quick_infer_expr_ty(&cargs[0])
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            self.sema.sync_trait_impl_index();
            let mut matched_res: Option<TypeId> = None;
            let mut multi = false;
            let imp_idxs = self
                .sema
                .trait_impls_by_trait
                .get(&from_tid)
                .cloned()
                .unwrap_or_default();
            for idx in imp_idxs {
                let (imp_mod, imp_gens, imp_target, imp_targs, imp_resolved) = {
                    let imp = &self.sema.trait_impls[idx];
                    (
                        imp.mod_id,
                        imp.block.generics.clone(),
                        imp.block.target.clone(),
                        imp.block
                            .trait_path
                            .as_ref()
                            .map_or_else(Vec::new, |(_, a)| a.clone()),
                        imp.resolved_target,
                    )
                };
                if let Some(rt) = imp_resolved
                    && rt != exp_ty
                {
                    continue;
                }
                let subst_opt = if imp_resolved == Some(exp_ty) {
                    Some(SubstEnv::default())
                } else {
                    self.sema
                        .match_impl_target(&imp_gens, &imp_target, exp_ty, imp_mod)
                        .or_else(|| {
                            let GenericArg::Type(src_te) = imp_targs.first()? else {
                                return None;
                            };
                            let TypeExprKind::Path {
                                segs: ssegs,
                                args: sargs,
                            } = &src_te.kind
                            else {
                                return None;
                            };
                            if sargs.len() != 2
                                || self
                                    .sema
                                    .resolve_generic_type_path(ssegs, imp_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                    != Some(res_gid)
                            {
                                return None;
                            }
                            let GenericArg::Type(err_te) = &sargs[1] else {
                                return None;
                            };
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &imp_target,
                                exp_ty,
                                &imp_gens,
                                &mut inf_t,
                                &mut inf_c,
                                imp_mod,
                                None,
                            );
                            self.sema.unify_type_expr(
                                err_te,
                                err_ty,
                                &imp_gens,
                                &mut inf_t,
                                &mut inf_c,
                                imp_mod,
                                Some(exp_ty),
                            );
                            let resolved_t = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )?;
                            if resolved_t != exp_ty {
                                return None;
                            }
                            Some(SubstEnv {
                                types: inf_t,
                                consts: inf_c,
                                ..SubstEnv::default()
                            })
                        })
                };
                let Some(mut subst) = subst_opt else {
                    continue;
                };
                if let Some(GenericArg::Type(src_te)) = imp_targs.first() {
                    self.sema.push_subst(subst.clone());
                    let mut src_res = self.sema.resolve_type(src_te, imp_mod, Some(exp_ty)).ok();
                    self.sema.pop_subst();
                    if src_res.is_none()
                        && let TypeExprKind::Path {
                            segs: ssegs,
                            args: sargs,
                        } = &src_te.kind
                        && sargs.len() == 2
                        && let GenericArg::Type(err_te) = &sargs[1]
                        && self
                            .sema
                            .resolve_generic_type_path(ssegs, imp_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == Some(res_gid)
                    {
                        let mut inf_t = subst.types.clone();
                        let mut inf_c = subst.consts.clone();
                        self.sema.unify_type_expr(
                            err_te,
                            err_ty,
                            &imp_gens,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            Some(exp_ty),
                        );
                        subst.types = inf_t;
                        subst.consts = inf_c;
                        self.sema.push_subst(subst);
                        src_res = self.sema.resolve_type(src_te, imp_mod, Some(exp_ty)).ok();
                        self.sema.pop_subst();
                    }
                    if let Some(src_ty) = src_res
                        && self
                            .sema
                            .mono_type_origin
                            .get(&src_ty)
                            .is_some_and(|(og, margs)| {
                                *og == res_gid
                                    && margs.len() == 2
                                    && matches!(margs[1], MonoArg::Type(et) if et == err_ty)
                            })
                    {
                        if matched_res.is_some_and(|p| p != src_ty) {
                            multi = true;
                            break;
                        }
                        matched_res = Some(src_ty);
                    }
                }
            }
            if !multi && let Some(src_ty) = matched_res {
                recv_exp = Some(src_ty);
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && is_bare_none_path(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            self.sema.sync_trait_impl_index();
            let cands = self.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched_opt: Option<TypeId> = None;
            let mut multi = false;
            for imp_idx in cands {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(src_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let src_res = self.sema.resolve_type(src_te, imp_mod, Some(exp_ty)).ok();
                    self.sema.pop_subst();
                    if let Some(src_ty) = src_res
                        && self
                            .sema
                            .mono_type_origin
                            .get(&src_ty)
                            .is_some_and(|(og, _)| *og == opt_gid)
                    {
                        if matched_opt.is_some_and(|p| p != src_ty) {
                            multi = true;
                            break;
                        }
                        matched_opt = Some(src_ty);
                    }
                }
            }
            if !multi && let Some(src_ty) = matched_opt {
                recv_exp = Some(src_ty);
            }
        }
        if recv_exp.is_none()
            && method != "into"
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && is_bare_none_path(receiver)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Some((_, emargs)) = self.sema.mono_type_origin.get(&exp_ty)
            && emargs.len() == 1
            && let MonoArg::Type(inner_opt) = emargs[0]
            && self
                .sema
                .mono_type_origin
                .get(&inner_opt)
                .is_some_and(|(og, _)| *og == opt_gid)
        {
            recv_exp = Some(inner_opt);
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Array(es) = &receiver.kind
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
        {
            let gname = self.sema.generic_types[egid.0 as usize].name.as_str();
            if !es.is_empty()
                && matches!(gname, "HashMap" | "BTreeMap")
                && emargs.len() >= 2
                && let (MonoArg::Type(kty), MonoArg::Type(vty)) = (&emargs[0], &emargs[1])
                && !self.sema.types.is_unsized(*kty)
                && !self.sema.types.is_unsized(*vty)
            {
                let pair_ty = self.sema.types.intern_tuple(vec![*kty, *vty]);
                recv_exp = Some(self.sema.types.intern_array(pair_ty, es.len() as u64));
            } else if matches!(gname, "Vec" | "VecDeque" | "BTreeSet" | "HashSet")
                && let Some(MonoArg::Type(ety)) = emargs.first()
                && !self.sema.types.is_unsized(*ety)
            {
                recv_exp = Some(self.sema.types.intern_array(*ety, es.len() as u64));
            } else if matches!(gname, "Box" | "Arc" | "Rc")
                && let Some(MonoArg::Type(inner)) = emargs.first()
                && let TypeKind::Slice(ety) = self.sema.types.get(*inner).clone()
                && !self.sema.types.is_unsized(ety)
            {
                recv_exp = Some(self.sema.types.intern_array(ety, es.len() as u64));
            }
        }
        if recv_exp.is_none()
            && matches!(method, "get" | "get_mut")
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Array(es) = &receiver.kind
            && !es.is_empty()
            && es.iter().any(is_untyped_int_expr)
            && let Some(elem_ty) = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .and_then(|v| self.sema.types.deref_inner(v.fields[0].ty)),
                    _ => None,
                })
                .or_else(|| {
                    self.try_ok_hint
                        .and_then(|t| self.sema.types.deref_inner(t))
                })
            && self.sema.types.is_numeric(elem_ty)
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, es.len() as u64));
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::MethodCall {
                receiver: arr_e,
                method: rm,
                args: rargs,
                ty_args: rta,
            } = &receiver.kind
            && matches!(rm.as_str(), "as_slice" | "as_mut_slice")
            && rargs.is_empty()
            && rta.is_empty()
            && matches!(&arr_e.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            // `[].as_slice().into()` -> find unique `impl From<&[T]> for exp_ty`.
            self.sema.sync_trait_impl_index();
            let cands = self.sema.collect_trait_impl_candidates(from_tid, exp_ty);
            let mut matched: Option<TypeId> = None;
            let mut multi = false;
            for imp_idx in cands {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(from_te)) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                if let Some(subst) =
                    self.sema
                        .match_impl_target(&block.generics, &block.target, exp_ty, imp_mod)
                {
                    self.sema.push_subst(subst);
                    let resolved = self.sema.resolve_type(from_te, imp_mod, Some(exp_ty));
                    self.sema.pop_subst();
                    if let Ok(from_ty) = resolved
                        && let TypeKind::Ref { inner, .. } = self.sema.types.get(from_ty).clone()
                        && matches!(self.sema.types.get(inner), TypeKind::Slice(_))
                    {
                        if matched.is_some_and(|m| m != from_ty) {
                            multi = true;
                            break;
                        }
                        matched = Some(from_ty);
                    }
                }
            }
            if !multi && matched.is_some() {
                recv_exp = matched;
            }
        }
        if recv_exp.is_none()
            && matches!(method, "as_slice" | "as_mut_slice")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(inner) = self.sema.types.deref_inner(exp_ty)
            && let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
            && !self.sema.types.is_unsized(elem)
        {
            match &receiver.kind {
                ExprKind::Array(es) if es.is_empty() || es.iter().all(is_untyped_int_expr) => {
                    recv_exp = Some(self.sema.types.intern_array(elem, es.len() as u64));
                }
                ExprKind::ArrayRepeat { value, count } if is_untyped_int_expr(value) => {
                    if let Ok((cv, _)) =
                        self.sema
                            .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                        && let Some(n) = cv.as_i128().filter(|&n| n >= 0)
                    {
                        recv_exp = Some(self.sema.types.intern_array(elem, n as u64));
                    }
                }
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        super::is_var_path(t, "__vec_lit")
                            || super::is_var_path(t, "__vec_buf")
                            || super::is_var_path(t, "__v")
                    }) =>
                {
                    if let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(elem)],
                            receiver.span,
                        )
                    {
                        recv_exp = Some(vty);
                    }
                }
                _ => {}
            }
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && self.expr_has_unbound_generic_ret(receiver)
        {
            recv_exp = Some(exp_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "as_ptr" | "as_mut_ptr")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ptr { inner: elem, .. } = self.sema.types.get(exp_ty).clone()
            && !self.sema.types.is_unsized(elem)
        {
            match &receiver.kind {
                ExprKind::Array(es)
                    if !es.is_empty()
                        && es.iter().any(|e| {
                            is_untyped_int_expr(e) || super::ast_util::is_untyped_float_expr(e)
                        }) =>
                {
                    recv_exp = Some(self.sema.types.intern_array(elem, es.len() as u64));
                }
                ExprKind::ArrayRepeat { value, count }
                    if is_untyped_int_expr(value)
                        || super::ast_util::is_untyped_float_expr(value) =>
                {
                    if let Ok((cv, _)) =
                        self.sema
                            .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                        && let Some(n) = cv.as_i128()
                        && n >= 0
                    {
                        recv_exp = Some(self.sema.types.intern_array(elem, n as u64));
                    }
                }
                _ => {}
            }
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Ref { inner, .. } = *self.sema.types.get(exp_ty)
            && !self.sema.types.is_unsized(inner)
            && let ExprKind::MethodCall {
                receiver: cast_base,
                method: cast_m,
                ty_args: cast_ta,
                args: cast_args,
            } = &receiver.kind
            && cast_m == "cast"
            && cast_ta.is_empty()
            && cast_args.is_empty()
            && let Some(bty) = self.quick_infer_expr_ty(cast_base)
            && let Some(&(nn_gid, _)) = self.sema.mono_type_origin.get(&bty)
            && self.sema.generic_types[nn_gid.0 as usize].name == "NonNull"
            && let Ok(nn_ty) =
                self.sema
                    .instantiate_generic_type_mono(nn_gid, vec![MonoArg::Type(inner)], span)
        {
            recv_exp = Some(nn_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && (expr_needs_inference_hint(receiver) || self.expr_has_unbound_generic_ret(receiver))
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
        {
            if Some(egid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = emargs.first()
                && let Some(inner) = self.sema.types.deref_inner(ref_ty)
                && !self.sema.types.is_unsized(inner)
                && let Ok(opt_ty) =
                    self.sema
                        .instantiate_generic_type_mono(egid, vec![MonoArg::Type(inner)], span)
            {
                recv_exp = Some(opt_ty);
            } else if Some(egid) == self.sema.core_result_gid()
                && emargs.len() == 2
                && let (MonoArg::Type(ok_ref), MonoArg::Type(err_ref)) = (&emargs[0], &emargs[1])
                && let (Some(ok_in), Some(err_in)) = (
                    self.sema.types.deref_inner(*ok_ref),
                    self.sema.types.deref_inner(*err_ref),
                )
                && !self.sema.types.is_unsized(ok_in)
                && !self.sema.types.is_unsized(err_in)
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(ok_in), MonoArg::Type(err_in)],
                    span,
                )
            {
                recv_exp = Some(res_ty);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "iter" | "iter_mut")
            && args.is_empty()
            && ty_args.is_empty()
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && matches!(
                self.sema.generic_types[egid.0 as usize].name.as_str(),
                "SliceIter" | "SliceIterMut" | "Iter" | "IterMut"
            )
            && let Some(&MonoArg::Type(elem_ty)) = emargs.first()
            && !self.sema.types.is_unsized(elem_ty)
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "map"
                    | "filter"
                    | "filter_map"
                    | "flat_map"
                    | "enumerate"
                    | "rev"
                    | "skip"
                    | "take"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "cloned"
                    | "copied"
                    | "inspect"
                    | "step_by"
            )
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && let gname = self.sema.generic_types[egid.0 as usize].name.as_str()
            && matches!(
                (method, gname),
                ("map", "Map")
                    | ("filter", "Filter")
                    | ("filter_map", "FilterMap")
                    | ("flat_map", "FlatMap")
                    | ("enumerate", "Enumerate")
                    | ("rev", "Rev")
                    | ("skip", "Skip")
                    | ("take", "Take")
                    | ("cycle", "Cycle")
                    | ("peekable", "Peekable")
                    | ("fuse", "Fuse")
                    | ("cloned", "Cloned")
                    | ("copied", "Copied")
                    | ("inspect", "Inspect")
                    | ("step_by", "StepBy")
            )
            && let Some(&MonoArg::Type(inner_iter_ty)) = emargs.first()
            && {
                let is_core_iter = self.sema.core_mod_id.is_some_and(|cm| {
                    self.sema.modules[cm]
                        .submodules
                        .get("iter")
                        .and_then(|&im| self.sema.modules[im].generic_types.get(gname))
                        == Some(&egid)
                });
                let mut cur = receiver;
                let mut has_empty_arr = false;
                for _ in 0..8 {
                    match &cur.kind {
                        ExprKind::Array(es) if es.is_empty() => {
                            has_empty_arr = true;
                            break;
                        }
                        ExprKind::MethodCall { receiver: r, .. } => cur = r,
                        _ => break,
                    }
                }
                has_empty_arr || (is_core_iter && self.expr_has_unbound_generic_ret(receiver))
            }
        {
            recv_exp = Some(inner_iter_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "as_ref" | "as_mut" | "as_slice" | "as_mut_slice")
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(inner) = self.sema.types.deref_inner(exp_ty)
            && let TypeKind::Slice(elem_ty) = self.sema.types.get(inner).clone()
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, 0));
        }
        if recv_exp.is_none()
            && method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            self.sema.sync_trait_impl_index();
            let from_impls = self
                .sema
                .trait_impls_by_trait
                .get(&from_tid)
                .cloned()
                .unwrap_or_default();
            for imp_idx in from_impls {
                let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Array(elem_te, _),
                    ..
                })) = block
                    .trait_path
                    .as_ref()
                    .and_then(|(_, targs)| targs.first())
                else {
                    continue;
                };
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &block.target,
                    exp_ty,
                    &block.generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                if let Some(resolved_target) =
                    self.try_resolve_under(&block.target, imp_mod, None, None, &inf_t, &inf_c)
                    && resolved_target == exp_ty
                    && let Some(elem_ty) =
                        self.try_resolve_under(elem_te, imp_mod, Some(exp_ty), None, &inf_t, &inf_c)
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
            } else if let Some(inner_box) = self
                .sema
                .box_inner_ty(exp_ty)
                .or_else(|| self.sema.rc_inner_ty(exp_ty))
                && let TypeKind::Slice(elem) = *self.sema.types.get(inner_box)
                && !self.sema.types.is_unsized(elem)
                && (matches!(
                    &receiver.kind,
                    ExprKind::Block { block: vb, .. }
                        if vb.tail.as_deref().is_some_and(|t| {
                            super::is_var_path(t, "__v")
                                || super::is_var_path(t, "__vec_lit")
                                || super::is_var_path(t, "__vec_buf")
                        })
                ) || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && segs.len() >= 2
                                    && segs[segs.len() - 2] == "Vec"
                        )
                ))
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    receiver.span,
                )
            {
                recv_exp = Some(vty);
            } else if let ExprKind::MethodCall { args: margs, .. } = &receiver.kind
                && let Some(sl_gid) = margs.iter().find_map(|a| {
                    let ExprKind::StructLit { path, ty_args, .. } = &a.kind else {
                        return None;
                    };
                    if !ty_args.is_empty() {
                        return None;
                    }
                    self.sema
                        .resolve_generic_type_path(path, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                })
            {
                let sl_name = self.sema.generic_types[sl_gid.0 as usize].name.clone();
                fn te_mentions_ident(te: &TypeExpr, needle: &str) -> bool {
                    match &te.kind {
                        TypeExprKind::Path { segs, args } => {
                            segs.last().map(String::as_str) == Some(needle)
                                || args.iter().any(|ga| match ga {
                                    GenericArg::Type(t) => te_mentions_ident(t, needle),
                                    _ => false,
                                })
                        }
                        TypeExprKind::Tuple(es) => es.iter().any(|t| te_mentions_ident(t, needle)),
                        TypeExprKind::Ref { inner, .. }
                        | TypeExprKind::Ptr { inner, .. }
                        | TypeExprKind::Slice(inner)
                        | TypeExprKind::Array(inner, _) => te_mentions_ident(inner, needle),
                        _ => false,
                    }
                }
                self.sema.sync_trait_impl_index();
                let from_impls = self
                    .sema
                    .trait_impls_by_trait
                    .get(&from_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut uniq_src: Option<TypeId> = None;
                let mut multi = false;
                for imp_idx in from_impls {
                    let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                    let block = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                    let Some(GenericArg::Type(src_te)) = block
                        .trait_path
                        .as_ref()
                        .and_then(|(_, targs)| targs.first())
                    else {
                        continue;
                    };
                    if !te_mentions_ident(src_te, &sl_name) {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &block.target,
                        exp_ty,
                        &block.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        None,
                    );
                    if let Some(resolved_target) =
                        self.try_resolve_under(&block.target, imp_mod, None, None, &inf_t, &inf_c)
                        && resolved_target == exp_ty
                        && let Some(src_ty) = self.try_resolve_under(
                            src_te,
                            imp_mod,
                            Some(exp_ty),
                            None,
                            &inf_t,
                            &inf_c,
                        )
                    {
                        if uniq_src.is_some_and(|u| u != src_ty) {
                            multi = true;
                            break;
                        }
                        uniq_src = Some(src_ty);
                    }
                }
                if !multi {
                    recv_exp = uniq_src;
                }
            }
        }
        if recv_exp.is_none()
            && method == "pipe"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: a_ta,
            } = &args[0].kind
            && parent_ty_args.is_empty()
            && a_ta.is_empty()
        {
            if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                if tpl.decl.params.len() == 1
                    && let Some(FnParam::Typed { ty: p0_te, .. }) = tpl.decl.params.first()
                    && let Some(ret_te) = &tpl.decl.ret
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        ret_te,
                        exp_ty,
                        &tpl.decl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl.mod_id,
                        None,
                    );
                    if let Some(res_ret) =
                        self.try_resolve_under(ret_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                        && res_ret == exp_ty
                        && let Some(p0_ty) =
                            self.try_resolve_under(p0_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                    {
                        recv_exp = Some(p0_ty);
                    }
                }
            } else if segs.len() >= 2
                && let Some(raw_gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                    self.unwrap_generic_type_alias(raw_gid),
                    segs.last().unwrap(),
                )
                && fdecl.params.len() == 1
                && let Some(FnParam::Typed { ty: p0_te, .. }) = fdecl.params.first()
                && let Some(ret_te) = &fdecl.ret
            {
                let ret_rep = super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_rep, exp_ty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                );
                let p0_rep = super::ast_util::replace_self_type_expr(p0_te, &imp.block.target);
                if let Some(res_ret) =
                    self.try_resolve_under(&ret_rep, imp.mod_id, None, None, &inf_t, &inf_c)
                    && res_ret == exp_ty
                    && let Some(p0_ty) =
                        self.try_resolve_under(&p0_rep, imp.mod_id, None, None, &inf_t, &inf_c)
                {
                    recv_exp = Some(p0_ty);
                }
            } else if let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                && let Some(vidx) = self
                    .sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    .filter(|(ety, _)| *ety == exp_ty)
                    .map(|(_, idx)| idx)
                    .or_else(|| {
                        let (gid, idx) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                        let (egid, _) = self.sema.mono_type_origin.get(&exp_ty)?;
                        (self.unwrap_generic_type_alias(gid) == *egid).then_some(idx)
                    })
                && let Some(v) = et.variants.get(vidx)
                && v.is_tuple
                && v.fields.len() == 1
            {
                recv_exp = Some(v.fields[0].ty);
            } else if let TypeKind::Struct(st) = self.sema.types.get(exp_ty).clone()
                && st.is_tuple
                && st.fields.len() == 1
                && (self.sema.resolve_type_path(segs, self.mod_id, self.self_ty) == Some(exp_ty)
                    || self
                        .sema
                        .resolve_generic_type_path(segs, self.mod_id)
                        .is_some_and(|gid| {
                            self.sema
                                .mono_type_origin
                                .get(&exp_ty)
                                .is_some_and(|(egid, _)| {
                                    self.unwrap_generic_type_alias(gid) == *egid
                                })
                        }))
            {
                recv_exp = Some(st.fields[0].ty);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && Some(egid) == self.sema.core_option_gid()
            && let Some(&MonoArg::Type(mapped_ty)) = emargs.first()
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            let mut body_e = cbody.as_ref();
            while let ExprKind::Block { block, .. } = &body_e.kind
                && block.stmts.is_empty()
                && let Some(t) = block.tail.as_deref()
            {
                body_e = t;
            }
            if let ExprKind::Field {
                base,
                field: FieldName::Named(fname),
            } = &body_e.kind
                && super::is_var_path(base, pname)
            {
                let inner_recv = match &receiver.kind {
                    ExprKind::Try(i) => i.as_ref(),
                    _ => receiver,
                };
                if let ExprKind::Call { callee, .. } = &inner_recv.kind
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let sgid = self.unwrap_generic_type_alias(raw_gid);
                    let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                    if stpl.generics.len() == 1
                        && let GenericParam::Type { name: tparam, .. } = &stpl.generics[0]
                        && let GenericTypeKind::Struct(sd) = &stpl.kind
                        && let StructKind::Named(nfs) = &sd.kind
                        && nfs.iter().any(|f| {
                            f.name == *fname
                                && matches!(
                                    &f.ty.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == tparam
                                )
                        })
                        && let Ok(struct_ty) = self.sema.instantiate_generic_type_mono(
                            sgid,
                            vec![MonoArg::Type(mapped_ty)],
                            span,
                        )
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(opt_struct_ty) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(struct_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(opt_struct_ty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "inspect" | "inspect_err")
            && args.len() == 1
            && ty_args.is_empty()
        {
            if let Some(exp_ty) = expected {
                recv_exp = Some(exp_ty);
            } else if map_recv_try_ok.is_none() {
                map_recv_try_ok = self.try_ok_hint;
            }
        } else if recv_exp.is_none()
            && method == "or_raise"
            && args.len() == 1
            && ty_args.is_empty()
            && map_recv_try_ok.is_none()
        {
            map_recv_try_ok = self.try_ok_hint;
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
            && matches!(method, "or" | "or_else")
            && args.len() == 1
            && let Some(exp_ty) = expected
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
        {
            let recv_is_map_result_ctor = matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "map"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                        )
            );
            let alt_opt = if recv_is_map_result_ctor {
                if method == "or" {
                    self.quick_infer_expr_ty(&args[0])
                } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                    self.quick_infer_expr_ty(body)
                } else {
                    None
                }
                .filter(|&ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                })
            } else {
                None
            };
            recv_exp = alt_opt.or(Some(exp_ty));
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
            } else if let Some(ft) = self.quick_infer_expr_ty(&args[0])
                && let TypeKind::FnPtr(fp) = self.sema.types.get(ft)
            {
                let ret = fp.ret;
                self.sema
                    .mono_type_origin
                    .get(&ret)
                    .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                    .then_some(ret)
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
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let mut eff_recv = receiver;
            while let ExprKind::Block { block, .. } = &eff_recv.kind {
                if let Some(t) = block.tail.as_deref() {
                    eff_recv = t;
                } else {
                    break;
                }
            }
            let ok_ty_from_recv = if let ExprKind::Call {
                callee,
                args: ok_args,
            } = &eff_recv.kind
                && ok_args.len() == 1
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args: ok_ta,
                } = &callee.kind
                && parent_ty_args.is_empty()
                && ok_ta.is_empty()
                && segs.last().map(String::as_str) == Some("Ok")
            {
                self.quick_infer_expr_ty(&ok_args[0])
            } else if matches!(
                &eff_recv.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "map"
                        && rargs.len() == 1
                        && matches!(&rargs[0].kind, ExprKind::Closure { body, .. }
                            if matches!(&body.kind, ExprKind::Tuple(es) if es.is_empty()))
            ) {
                Some(TY_UNIT)
            } else if let ExprKind::Block { block, .. } = &receiver.kind
                && let Some(tail) = block.tail.as_deref()
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &tail.kind
                && segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
            {
                let mut ok_e = None;
                for st in block.stmts.iter().rev() {
                    if let StmtKind::Let {
                        pat:
                            Pat {
                                kind: PatKind::Ident { name, .. },
                                ..
                            },
                        init:
                            Some(Expr {
                                kind: ExprKind::Call { callee, args: oa },
                                ..
                            }),
                        ..
                    } = &st.kind
                        && name == &segs[0]
                        && oa.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs: cs, parent_ty_args: cpa, ty_args: cta }
                                if cpa.is_empty()
                                    && cta.is_empty()
                                    && cs.last().map(String::as_str) == Some("Ok")
                        )
                    {
                        ok_e = Some(&oa[0]);
                        break;
                    }
                }
                ok_e.and_then(|e| self.quick_infer_expr_ty(e))
            } else if let Some(exp_ty) = expected
                && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1
                && let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &cparams[0].pat.kind
                && {
                    let mut inner_cb = cbody.as_ref();
                    while let ExprKind::Block { block, .. } = &inner_cb.kind {
                        if let Some(t) = block.tail.as_deref() {
                            inner_cb = t;
                        } else {
                            break;
                        }
                    }
                    matches!(
                        &inner_cb.kind,
                        ExprKind::MethodCall { method: cm, args: cargs, .. }
                            if cm == "map"
                                && cargs.len() == 1
                                && matches!(&cargs[0].kind, ExprKind::Closure { body: inner_b, .. }
                                    if super::is_var_path(inner_b, pname))
                    )
                }
            {
                Some(ok_v.fields[0].ty)
            } else {
                None
            };
            if let Some(ok_ty) = ok_ty_from_recv {
                let err_ty = expected
                    .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                    .or_else(|| {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &args[0].kind
                        else {
                            return None;
                        };
                        let mark = self.hint_env.len();
                        if let Some(cp0) = cparams.first() {
                            self.push_pat_hint_bindings(&cp0.pat, ok_ty, "");
                        }
                        let c_ret = self.quick_infer_expr_ty(cbody);
                        self.hint_env.truncate(mark);
                        c_ret.and_then(|rt| match self.sema.types.get(rt) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                    });
                if let Some(et) = err_ty
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(et)],
                        span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let ExprKind::Call {
                callee: ccallee,
                args: cargs,
            } = &cbody.kind
            && let Some(pidx) = cargs.iter().position(|ca| super::is_var_path(ca, pname))
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpta,
                ty_args: fta,
            } = &ccallee.kind
            && fsegs.len() >= 2
            && fpta.is_empty()
            && fta.is_empty()
            && let Some(fgid) = self
                .sema
                .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
            && let eff_fgid = self.unwrap_generic_type_alias(fgid)
            && {
                self.sema.sync_generic_impl_index();
                true
            }
            && let Some((_, imp, fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(eff_fgid, fsegs.last().unwrap())
            && let Some(ret_te) = &fdecl.ret
        {
            let mut all_gens = imp.block.generics.clone();
            all_gens.extend(fdecl.generics.iter().cloned());
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let ret_repl = super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
            self.sema.unify_type_expr(
                &ret_repl,
                ok_v.fields[0].ty,
                &all_gens,
                &mut inf_t,
                &mut inf_c,
                imp.mod_id,
                None,
            );
            let typed_params: Vec<&TypeExpr> = fdecl
                .params
                .iter()
                .filter_map(|p| match p {
                    FnParam::Typed { ty, .. } => Some(ty),
                    _ => None,
                })
                .collect();
            if let Some(in_ok_ty) = typed_params
                .get(pidx)
                .and_then(|pte| self.try_resolve_under(pte, imp.mod_id, None, None, &inf_t, &inf_c))
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(in_ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(true) = {
                let mut cur = cbody.as_ref();
                while let ExprKind::Block { block, .. } = &cur.kind {
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref()
                    {
                        cur = t;
                    } else {
                        break;
                    }
                }
                match &cur.kind {
                    ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } if super::ast_util::is_var_path(inner, pname) => Some(true),
                    _ => None,
                }
            }
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
            && let Some((out_ty, err_ty_opt)) = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                .and_then(|ok_v| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|err_v| (ok_v.fields[0].ty, Some(err_v.fields[0].ty)))
                })
                .or_else(|| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|sv| (sv.fields[0].ty, None))
                })
            && let ExprKind::MethodCall {
                receiver: inner_r,
                method: inner_m,
                ty_args: inner_ta,
                ..
            } = &receiver.kind
            && inner_ta.is_empty()
            && let Some(inner_rty_raw) = self.quick_infer_expr_ty(inner_r)
        {
            let inner_rty = self
                .sema
                .types
                .deref_inner(inner_rty_raw)
                .unwrap_or(inner_rty_raw);
            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                .sema
                .find_generic_impl_method(inner_rty, inner_m)
                .or_else(|| self.sema.find_trait_impl_method(inner_rty, inner_m, None))
                && fdecl.generics.len() == 1
                && let GenericParam::Type { name: gp_name, .. } = &fdecl.generics[0]
                && let Some(ret_te) = &fdecl.ret
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &ret_te.kind
                && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(wrap_te)) = rargs.first()
            {
                let mut inf_t = BTreeMap::new();
                inf_t.insert(gp_name.clone(), out_ty);
                let empty_c = BTreeMap::new();
                if let Some(wrap_ty) = self.try_resolve_under(
                    wrap_te,
                    fn_mod,
                    Some(inner_rty),
                    Some(&imp_subst),
                    &inf_t,
                    &empty_c,
                ) && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    && self
                        .sema
                        .resolve_assoc_type(wrap_ty, Some(deref_tid), "Target")
                        == Some(out_ty)
                {
                    if let Some(err_ty) = err_ty_opt {
                        if let Some(res_gid) = self.sema.core_result_gid()
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(wrap_ty), MonoArg::Type(err_ty)],
                                span,
                            )
                        {
                            recv_exp = Some(rt);
                        }
                    } else if let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(wrap_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(ot);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: a_targs,
            } = &args[0].kind
            && parent_ty_args.is_empty()
            && a_targs.is_empty()
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
        {
            let ok_err = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                .and_then(|ok_v| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|err_v| (ok_v.fields[0].ty, Some(err_v.fields[0].ty)))
                })
                .or_else(|| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|sv| (sv.fields[0].ty, None))
                });
            if let Some((out_ty, err_ty_opt)) = ok_err {
                let in_ty = match self.sema.types.get(out_ty).clone() {
                    TypeKind::Struct(st)
                        if st.is_tuple
                            && st.fields.len() == 1
                            && (self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                == Some(out_ty)
                                || self
                                    .sema
                                    .resolve_generic_type_path(segs, self.mod_id)
                                    .is_some_and(|gid| {
                                        self.sema.mono_type_origin.get(&out_ty).is_some_and(
                                            |(egid, _)| {
                                                self.unwrap_generic_type_alias(gid) == *egid
                                            },
                                        )
                                    })) =>
                    {
                        Some(st.fields[0].ty)
                    }
                    TypeKind::Enum(out_et) => self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .filter(|(ety, _)| *ety == out_ty)
                        .map(|(_, idx)| idx)
                        .or_else(|| {
                            let (gid, idx) = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                            let (egid, _) = self.sema.mono_type_origin.get(&out_ty)?;
                            (self.unwrap_generic_type_alias(gid) == *egid).then_some(idx)
                        })
                        .and_then(|vidx| out_et.variants.get(vidx))
                        .filter(|v| v.is_tuple && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
                .or_else(|| {
                    // `Option::map(T::from)` / `Result::map(T::from)` when `T` has a unique
                    // concrete `From<S>` impl (excluding reflexive `From<T> for T`).
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("from")
                        && self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        ) == Some(out_ty)
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        self.sema.sync_trait_impl_index();
                        let cands = self.sema.collect_trait_impl_candidates(from_tid, out_ty);
                        let mut uniq: Option<TypeId> = None;
                        let mut multi = false;
                        for imp_idx in cands {
                            let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                            let blk = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                            let Some(GenericArg::Type(from_te)) =
                                blk.trait_path.as_ref().and_then(|(_, ta)| ta.first())
                            else {
                                continue;
                            };
                            let Some(subst) = self.sema.match_impl_target(
                                &blk.generics,
                                &blk.target,
                                out_ty,
                                imp_mod,
                            ) else {
                                continue;
                            };
                            self.sema.push_subst(subst);
                            let resolved = self.sema.resolve_type(from_te, imp_mod, Some(out_ty));
                            self.sema.pop_subst();
                            if let Ok(src_ty) = resolved
                                && src_ty != out_ty
                                && !self.sema.types.is_unsized(src_ty)
                            {
                                if uniq.is_some_and(|p| p != src_ty) {
                                    multi = true;
                                    break;
                                }
                                uniq = Some(src_ty);
                            }
                        }
                        (!multi).then_some(uniq).flatten()
                    } else {
                        None
                    }
                });
                if let Some(in_ok_ty) = in_ty {
                    if let Some(err_ty) = err_ty_opt
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(in_ok_ty), MonoArg::Type(err_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(rt);
                    } else if err_ty_opt.is_none()
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(in_ok_ty)],
                            span,
                        )
                    {
                        recv_exp = Some(ot);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let ExprKind::MethodCall {
                receiver: inner_r,
                method: inner_m,
                args: inner_a,
                ..
            } = &receiver.kind
            && inner_m == "and_then"
            && inner_a.len() == 1
            && let ExprKind::Call {
                callee,
                args: ok_args,
            } = &inner_r.kind
            && ok_args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("Ok")
            && let Some(ok_ty) = self.quick_infer_expr_ty(&ok_args[0])
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_v.fields[0].ty)],
                span,
            )
        {
            recv_exp = Some(rt);
        }
        if recv_exp.is_none()
            && matches!(method, "context" | "with_context")
            && self.receiver_is_option_like(receiver)
            && let Some(ok_ty) = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
                .or(self.try_ok_hint)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_ty)], span)
        {
            recv_exp = Some(ot);
        }
        if recv_exp.is_none()
            && matches!(method, "context" | "with_context")
            && let ExprKind::Call {
                callee,
                args: err_args,
            } = &receiver.kind
            && err_args.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: err_ta,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && err_ta.is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && let Some(err_ty) = self.quick_infer_expr_ty(&err_args[0])
            && let Some(res_gid) = self.sema.core_result_gid()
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
                .or(self.try_ok_hint)
                .unwrap_or(TY_UNIT);
            if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                span,
            ) {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "to_owned"
            && args.is_empty()
            && ty_args.is_empty()
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(exp_ty) = expected
            && let Some(elem) = self.sema.vec_elem_ty(exp_ty)
            && !self.sema.types.is_unsized(elem)
        {
            let sl = self.sema.types.intern_slice(elem);
            recv_exp = Some(self.sema.types.intern_ref(false, sl));
        }
        if recv_exp.is_none()
            && matches!(method, "map_or" | "map_or_else")
            && args.len() == 2
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[1].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            let from_exp_ctor = expected.and_then(|exp_ty| {
                if let ExprKind::Tuple(tes) = &cbody.kind
                    && let TypeKind::Tuple(tt) = self.sema.types.get(exp_ty).clone()
                    && tes.len() == tt.elems.len()
                {
                    for (te, &et) in tes.iter().zip(tt.elems.iter()) {
                        if let Some(t) = self.unwrap_var_use(te, cname, et) {
                            return Some(t);
                        }
                    }
                }
                let ExprKind::Call {
                    callee: ccal,
                    args: cargs,
                } = &cbody.kind
                else {
                    return None;
                };
                let ExprKind::Path { segs: csegs, .. } = &ccal.kind else {
                    return None;
                };
                let vname = csegs.last()?;
                match self.sema.types.get(exp_ty).clone() {
                    TypeKind::Enum(en) => {
                        let v = en.variants.iter().find(|v| v.name == *vname)?;
                        for (ca, vf) in cargs.iter().zip(v.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(ca, cname, vf.ty) {
                                return Some(t);
                            }
                        }
                        None
                    }
                    TypeKind::Struct(st) if st.is_tuple && st.name == *vname => {
                        for (ca, sf) in cargs.iter().zip(st.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(ca, cname, sf.ty) {
                                return Some(t);
                            }
                        }
                        None
                    }
                    _ => None,
                }
            });
            if let Some(pt) = from_exp_ctor.or_else(|| self.scan_expr_for_var_hint(cname, cbody))
                && !self.sema.types.is_unsized(pt)
            {
                if self.receiver_is_option_like(receiver)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(pt)],
                        span,
                    )
                {
                    recv_exp = Some(ot);
                } else if !self.receiver_is_option_like(receiver)
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(pt), MonoArg::Type(TY_UNIT)],
                        span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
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
            && !(matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "and_then"
                        && rargs.len() == 1
                        && matches!(&rargs[0].kind, ExprKind::Closure { .. })
            ) && !self.expr_has_unbound_generic_ret(receiver))
        {
            let cbody_is_option = method == "and_then" && {
                let mark = self.hint_env.len();
                self.hint_env.push((cname.clone(), Some(pt)));
                let is_opt = self.quick_infer_expr_ty(cbody).is_some_and(|ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                });
                self.hint_env.truncate(mark);
                is_opt
            };
            if (self.receiver_is_option_like(receiver)
                || cbody_is_option
                || expected.is_some_and(|et| {
                    self.sema
                        .mono_type_origin
                        .get(&et)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                }))
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) =
                    self.sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(pt)], span)
            {
                recv_exp = Some(ot);
            } else if !self.receiver_is_option_like(receiver)
                && !cbody_is_option
                && let Some(et) = expected
                && let Some(err_ty) = match self.sema.types.get(et) {
                    TypeKind::Enum(en) => en
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(pt), MonoArg::Type(err_ty)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::MethodCall {
                receiver: inner_r,
                method: inner_m,
                ty_args: inner_ta,
                ..
            } = &receiver.kind
            && inner_ta.is_empty()
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: ename,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(raw_obj_ty) = self.quick_infer_expr_ty(inner_r)
        {
            fn find_iter_closure_param_ty(var: &str, e: &Expr) -> Option<TypeExpr> {
                match &e.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } => {
                        if super::is_var_path(receiver, var)
                            && matches!(
                                method.as_str(),
                                "map" | "flat_map" | "filter_map" | "for_each"
                            )
                            && args.len() == 1
                            && let ExprKind::Closure { params, .. } = &args[0].kind
                            && params.len() == 1
                            && let Some(pte) = &params[0].ty
                            && !super::ast_util::type_expr_has_infer(pte)
                        {
                            return Some(pte.clone());
                        }
                        find_iter_closure_param_ty(var, receiver)
                    }
                    ExprKind::Block { block, .. } => block
                        .tail
                        .as_deref()
                        .and_then(|t| find_iter_closure_param_ty(var, t)),
                    _ => None,
                }
            }
            if let Some(elem_te) = find_iter_closure_param_ty(ename, cbody)
                && let Ok(elem_ty) = self.sema.resolve_type(&elem_te, self.mod_id, self.self_ty)
            {
                let obj_ty = self
                    .sema
                    .types
                    .deref_inner(raw_obj_ty)
                    .unwrap_or(raw_obj_ty);
                if let Some((_, imp_sub, fdecl, _, fn_mod, _)) = self
                    .sema
                    .find_generic_impl_method(obj_ty, inner_m)
                    .or_else(|| self.sema.find_trait_impl_method(obj_ty, inner_m, None))
                    && fdecl.generics.len() == 1
                    && let Some(GenericParam::Type { name: gname, .. }) = fdecl.generics.first()
                    && let Some(ret_te) = &fdecl.ret
                    && let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &ret_te.kind
                    && rargs.len() == 1
                    && let GenericArg::Type(inner_ret_te) = &rargs[0]
                    && self
                        .sema
                        .resolve_generic_type_path(rsegs, fn_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        == self.sema.core_option_gid()
                    && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let cands: Vec<TypeId> = match self.sema.types.deref_inner(elem_ty) {
                        Some(di) if !self.sema.types.is_unsized(di) => vec![di, elem_ty],
                        _ => vec![elem_ty],
                    };
                    for cand_t in cands {
                        let mut sub_t = BTreeMap::new();
                        sub_t.insert(gname.clone(), cand_t);
                        if let Some(iter_ty) = self.try_resolve_under(
                            inner_ret_te,
                            fn_mod,
                            Some(obj_ty),
                            Some(&imp_sub),
                            &sub_t,
                            &BTreeMap::new(),
                        ) && self.sema.resolve_assoc_type(iter_ty, Some(it_tid), "Item")
                            == Some(elem_ty)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                            && let Ok(opt_iter) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(iter_ty)],
                                span,
                            )
                        {
                            recv_exp = Some(opt_iter);
                            break;
                        }
                    }
                }
            }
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
                } if parent_ty_args.is_empty() && a_ty_args.is_empty() => {
                    if segs.len() == 1
                        && let Some((_, lty)) = self.lookup_local(&segs[0])
                    {
                        self.sema
                            .closures
                            .get(&lty)
                            .and_then(|ci| (ci.params.len() == 1).then(|| ci.params[0]))
                            .or_else(|| match self.sema.types.get(lty) {
                                TypeKind::FnPtr(fp) if fp.params.len() == 1 => Some(fp.params[0]),
                                _ => None,
                            })
                    } else {
                        self.sema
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
                                        TypeKind::Struct(st)
                                            if st.is_tuple && st.fields.len() == 1 =>
                                        {
                                            Some(st.fields[0].ty)
                                        }
                                        _ => None,
                                    })
                            })
                    }
                }
                _ => None,
            };
            if let Some(et) = elem_hint
                && self.sema.types.is_int(et)
            {
                recv_exp = Some(self.sema.types.intern_array(et, elems.len() as u64));
            }
        }
        if recv_exp.is_none()
            && method == "try_into"
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let Some(ok_ty) = {
                if let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    Some(ok_v.fields[0].ty)
                } else {
                    None
                }
            }
            && let Some(box_inner) = self.sema.box_inner_ty(ok_ty)
            && let TypeKind::Array { elem, .. } = self.sema.types.get(box_inner).clone()
            && let Some(bgid) = self.sema.mono_type_origin.get(&ok_ty).map(|(g, _)| *g)
        {
            let sl = self.sema.types.intern_slice(elem);
            if let Ok(bsl) =
                self.sema
                    .instantiate_generic_type_mono(bgid, vec![MonoArg::Type(sl)], span)
            {
                recv_exp = Some(bsl);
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
            && matches!(method, "iter" | "iter_mut" | "into_iter")
            && args.is_empty()
            && matches!(&receiver.kind, ExprKind::Array(es) if es.is_empty())
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && matches!(
                self.sema.generic_types[egid.0 as usize].name.as_str(),
                "SliceIter" | "SliceIterMut" | "ArrayIntoIter" | "Iter" | "IterMut"
            )
            && let Some(&MonoArg::Type(elem)) = emargs.first()
        {
            recv_exp = Some(self.sema.types.intern_array(elem, 0));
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
        {
            let bname = self.sema.generic_types[bgid.0 as usize].name.as_str();
            if matches!(bname, "Bound" | "Option")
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
            } else if Some(bgid) == self.sema.core_result_gid()
                && bmargs.len() == 2
                && let MonoArg::Type(ok_t) = bmargs[0]
            {
                let ref_ok = self.sema.types.intern_ref(false, ok_t);
                if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    bgid,
                    vec![MonoArg::Type(ref_ok), bmargs[1].clone()],
                    span,
                ) {
                    recv_exp = Some(rt);
                }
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
            && let Some(exp_ty) = expected
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && let ExprKind::Path {
                segs: rsegs,
                parent_ty_args: rpta,
                ty_args: rta,
            } = &rcallee.kind
            && rsegs.len() >= 2
            && rpta.is_empty()
            && rta.is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&rsegs[..rsegs.len() - 1], self.mod_id)
        {
            let eff_gid = self.unwrap_generic_type_alias(raw_gid);
            let ctor_name = rsegs.last().unwrap().as_str();
            if let Some((_, m_imp, m_fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(eff_gid, method)
                && let Some(ref m_ret_te) = m_fdecl.ret
                && let Some((_, c_imp, c_fdecl, _)) = self
                    .sema
                    .find_generic_impl_for_type_template(eff_gid, ctor_name)
                && let TypeExprKind::Path {
                    args: ref m_targs, ..
                } = m_imp.block.target.kind
                && let TypeExprKind::Path {
                    args: ref c_targs, ..
                } = c_imp.block.target.kind
                && m_targs.len() == c_targs.len()
            {
                let mut m_all_gens = m_imp.block.generics.clone();
                m_all_gens.extend(m_fdecl.generics.iter().cloned());
                let mut m_inf_t = BTreeMap::new();
                let mut m_inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    m_ret_te,
                    exp_ty,
                    &m_all_gens,
                    &mut m_inf_t,
                    &mut m_inf_c,
                    m_imp.mod_id,
                    None,
                );
                let mut c_inf_t = BTreeMap::new();
                let mut c_inf_c = BTreeMap::new();
                for (m_ga, c_ga) in m_targs.iter().zip(c_targs.iter()) {
                    if let (GenericArg::Type(m_te), GenericArg::Type(c_te)) = (m_ga, c_ga)
                        && let Some(mt) = self.try_resolve_under(
                            m_te,
                            m_imp.mod_id,
                            None,
                            None,
                            &m_inf_t,
                            &m_inf_c,
                        )
                    {
                        self.sema.unify_type_expr(
                            c_te,
                            mt,
                            &c_imp.block.generics,
                            &mut c_inf_t,
                            &mut c_inf_c,
                            c_imp.mod_id,
                            None,
                        );
                    }
                }
                for (cp, ca) in c_fdecl.params.iter().zip(rargs.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = cp
                        && let Some(aty) = self.quick_infer_expr_ty(ca)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &c_imp.block.generics,
                            &mut c_inf_t,
                            &mut c_inf_c,
                            c_imp.mod_id,
                            None,
                        );
                    }
                }
                if !c_inf_t.is_empty() {
                    let mut subst = SubstEnv {
                        types: c_inf_t,
                        consts: c_inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema.bind_generic_trait_bound_args(
                        &c_imp.block.generics,
                        c_imp.mod_id,
                        None,
                        &mut subst,
                    );
                    self.sema.push_subst(subst);
                    let target_res = self
                        .sema
                        .resolve_type(&c_imp.block.target, c_imp.mod_id, None)
                        .ok();
                    self.sema.pop_subst();
                    if let Some(tty) = target_res {
                        recv_exp = Some(tty);
                    }
                }
            }
        }
        // Chained builder with unbound generic method return inferred from a closure argument's
        // return type (e.g. `chipset_builder.arc_mutex_device(name).on_pci_bus(..).add(|s| ...)`).
        if recv_exp.is_none()
            && args.len() == 1
            && let ExprKind::Closure { body: cbody, .. } = &args[0].kind
            && matches!(receiver.kind, ExprKind::MethodCall { .. })
            && let Some(cbody_ty) = match &cbody.kind {
                ExprKind::Async { body, .. } => {
                    let blk_expr = Expr {
                        kind: ExprKind::Block {
                            label: None,
                            is_unsafe: false,
                            block: body.clone(),
                        },
                        span: cbody.span,
                    };
                    self.quick_infer_expr_ty(&blk_expr)
                }
                _ => self.quick_infer_expr_ty(cbody),
            }
        {
            let mut root_call = receiver;
            for _ in 0..8 {
                if let ExprKind::MethodCall {
                    receiver: inner_r,
                    method: cur_m,
                    ..
                } = &root_call.kind
                    && !matches!(
                        cur_m.as_str(),
                        "and_then" | "map" | "flat_map" | "filter_map" | "or_else" | "map_err"
                    )
                    && matches!(inner_r.kind, ExprKind::MethodCall { .. })
                    && self.expr_has_unbound_generic_ret(inner_r)
                {
                    root_call = inner_r;
                } else {
                    break;
                }
            }
            if let ExprKind::MethodCall {
                receiver: r_obj,
                method: r_method,
                ty_args: r_ta,
                ..
            } = &root_call.kind
                && r_ta.is_empty()
                && self.expr_has_unbound_generic_ret(root_call)
                && let Some(r_obj_ty) = self.quick_infer_expr_ty(r_obj)
            {
                let r_obj_base = self.sema.types.deref_inner(r_obj_ty).unwrap_or(r_obj_ty);
                if let Some((_, r_imp_subst, r_fdecl, _, r_imp_mod, _)) =
                    self.sema.find_generic_impl_method(r_obj_base, r_method)
                    && let Some(ref r_ret_te) = r_fdecl.ret
                    && let TypeExprKind::Path {
                        segs: ret_segs,
                        args: ret_args,
                    } = &r_ret_te.kind
                    && let Some(raw_ret_gid) =
                        self.sema.resolve_generic_type_path(ret_segs, r_imp_mod)
                {
                    let eff_ret_gid = self.unwrap_generic_type_alias(raw_ret_gid);
                    if let Some((_, m_imp, m_fdecl, _)) = self
                        .sema
                        .find_generic_impl_for_type_template(eff_ret_gid, method)
                        && let Some(FnParam::Typed { ty: p1_te, .. }) = m_fdecl.params.get(1)
                    {
                        let fn_ret_te = match &p1_te.kind {
                            TypeExprKind::ImplFn(fb) => fb.ret.as_deref(),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                m_fdecl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name: fn_p,
                                        fn_bound: Some(fb),
                                        ..
                                    } if fn_p == &psegs[0] => fb.ret.as_deref(),
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(fb_ret_te) = fn_ret_te {
                            let mut m_all_gens = m_imp.block.generics.clone();
                            m_all_gens.extend(m_fdecl.generics.iter().cloned());
                            let mut m_inf_t = BTreeMap::new();
                            let mut m_inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                fb_ret_te,
                                cbody_ty,
                                &m_all_gens,
                                &mut m_inf_t,
                                &mut m_inf_c,
                                m_imp.mod_id,
                                None,
                            );
                            let mut r_subst = r_imp_subst;
                            if let TypeExprKind::Path {
                                args: ref m_targs, ..
                            } = m_imp.block.target.kind
                            {
                                let mut resolved_m_args: Vec<Option<TypeId>> = Vec::new();
                                for ga in m_targs {
                                    if let GenericArg::Type(te) = ga {
                                        resolved_m_args.push(self.try_resolve_under(
                                            te,
                                            m_imp.mod_id,
                                            None,
                                            None,
                                            &m_inf_t,
                                            &m_inf_c,
                                        ));
                                    }
                                }
                                let unbound_r_names: Vec<String> = r_fdecl
                                    .generics
                                    .iter()
                                    .filter_map(|gp| match gp {
                                        GenericParam::Type { name, .. }
                                            if !r_subst.types.contains_key(name) =>
                                        {
                                            Some(name.clone())
                                        }
                                        _ => None,
                                    })
                                    .collect();
                                let mut bound_any_unbound = false;
                                if unbound_r_names.len() == 1 {
                                    let inferred_t = resolved_m_args.into_iter().flatten().next();
                                    if let Some(it) = inferred_t {
                                        r_subst.types.insert(unbound_r_names[0].clone(), it);
                                        bound_any_unbound = true;
                                    }
                                } else {
                                    for (r_ga, m_opt) in ret_args.iter().zip(resolved_m_args.iter())
                                    {
                                        if let (
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs, args: pa },
                                                ..
                                            }),
                                            Some(mt),
                                        ) = (r_ga, m_opt)
                                            && segs.len() == 1
                                            && pa.is_empty()
                                            && unbound_r_names.contains(&segs[0])
                                        {
                                            r_subst.types.insert(segs[0].clone(), *mt);
                                            bound_any_unbound = true;
                                        }
                                    }
                                }
                                if !bound_any_unbound {
                                    r_subst.types.clear();
                                }
                            }
                            if !r_subst.types.is_empty() {
                                self.sema.push_subst(r_subst);
                                let res_ty = self
                                    .sema
                                    .resolve_type(r_ret_te, r_imp_mod, Some(r_obj_base))
                                    .ok();
                                self.sema.pop_subst();
                                if let Some(rt) = res_ty {
                                    recv_exp = Some(rt);
                                }
                            }
                        }
                    }
                }
            }
        }
        // Forward `expected` through `Self`-returning fluent builder methods when the receiver
        // has an unbound generic return type (e.g. `builder.arc_mutex_device(..).on_pci_bus(..)`
        // or `Canvas::default().background_color(...).x_bounds(...)`).
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && matches!(
                receiver.kind,
                ExprKind::MethodCall { .. } | ExprKind::Call { .. }
            )
            && ({
                let mut r_cur = receiver;
                while let ExprKind::MethodCall { receiver: ir, .. } = &r_cur.kind {
                    r_cur = ir;
                }
                self.expr_has_unbound_generic_ret(receiver)
                    || self.expr_has_unbound_generic_ret(r_cur)
                    || matches!(
                        &r_cur.kind,
                        ExprKind::Call { callee, args: rargs }
                            if rargs.is_empty()
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args: rta }
                                        if segs.len() >= 2
                                            && parent_ty_args.is_empty()
                                            && rta.is_empty()
                                            && segs.last().map(String::as_str) == Some("default")
                                )
                    )
            })
            && let Some((_, imp_subst, bfdecl, _, fn_mod, _)) =
                self.sema.find_generic_impl_method(exp_ty, method)
            && let Some(ref ret_te) = bfdecl.ret
            && (matches!(
                &ret_te.kind,
                TypeExprKind::Path { segs, args: ra }
                    if segs.len() == 1 && ra.is_empty() && segs[0] == "Self"
            ) || self.try_resolve_under(
                ret_te,
                fn_mod,
                Some(exp_ty),
                Some(&imp_subst),
                &BTreeMap::new(),
                &BTreeMap::new(),
            ) == Some(exp_ty))
        {
            recv_exp = Some(exp_ty);
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { .. } | ExprKind::Path { .. } | ExprKind::Call { .. }
            )
            && !matches!(
                method,
                "unwrap"
                    | "expect"
                    | "unwrap_or"
                    | "unwrap_or_else"
                    | "unwrap_or_default"
                    | "ok"
                    | "err"
                    | "map"
                    | "and_then"
                    | "or_else"
                    | "map_err"
                    | "ok_or"
                    | "ok_or_else"
                    | "ok_or_raise"
                    | "context"
                    | "with_context"
                    | "into"
                    | "try_into"
                    | "as_ref"
                    | "as_mut"
                    | "collect"
                    | "next"
                    | "cast"
                    | "cast_const"
                    | "cast_mut"
            )
            && ({
                let mut r_cur = receiver;
                while let ExprKind::MethodCall { receiver: ir, .. } = &r_cur.kind {
                    r_cur = ir;
                }
                self.expr_has_unbound_generic_ret(receiver)
                    || self.expr_has_unbound_generic_ret(r_cur)
            })
        {
            let opt_gid = self.sema.core_option_gid();
            let res_gid = self.sema.core_result_gid();
            let arg_quick_tys: Vec<Option<TypeId>> =
                args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
            let recv_call_ret_gid: Option<GenericTypeId> = if let ExprKind::Call { callee, .. } =
                &receiver.kind
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args: cta,
                } = &callee.kind
                && parent_ty_args.is_empty()
                && cta.is_empty()
                && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            {
                let gf = &self.sema.generic_fns[gfid.0 as usize];
                gf.decl.ret.as_ref().and_then(|rt| {
                    if let TypeExprKind::Path { segs: rsegs, .. } = &rt.kind {
                        self.sema
                            .resolve_generic_type_path(rsegs, gf.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    } else {
                        None
                    }
                })
            } else {
                None
            };
            let mut matched_ty: Option<TypeId> = None;
            let mut ambiguous = false;
            self.sema.sync_generic_impl_index();
            if recv_call_ret_gid.is_some() {
                self.sema.sync_trait_impl_index();
            }
            let gi_cands: Vec<usize> = self
                .sema
                .generic_impl_method_index
                .get(method)
                .map(|v| {
                    let mut seen = Vec::new();
                    for &(gi, _) in v {
                        if !seen.contains(&gi) {
                            seen.push(gi);
                        }
                    }
                    seen
                })
                .unwrap_or_default();
            for gi in gi_cands {
                let (imp_mod, imp_gens, imp_target, fdecl) = {
                    let imp = &self.sema.generic_impls[gi];
                    if let TypeExprKind::Path { segs: isegs, .. } = &imp.block.target.kind
                        && let Some(igid) = self.sema.resolve_generic_type_path(isegs, imp.mod_id)
                    {
                        if Some(igid) == opt_gid || Some(igid) == res_gid {
                            continue;
                        }
                        if let Some(rgid) = recv_call_ret_gid
                            && self.unwrap_generic_type_alias(igid) != rgid
                            && !self.sema.trait_impl_assoc_by_head.contains_key(&(
                                String::from("Target"),
                                crate::rust::sema::ImplTargetHead::Generic(rgid),
                            ))
                        {
                            continue;
                        }
                    }
                    let Some(fd) = imp.block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::Fn(f)
                            if f.name == method
                                && f.params.len() == args.len() + 1
                                && matches!(f.params.first(), Some(FnParam::SelfParam { .. })) =>
                        {
                            Some(f.clone())
                        }
                        _ => None,
                    }) else {
                        continue;
                    };
                    (
                        imp.mod_id,
                        imp.block.generics.clone(),
                        imp.block.target.clone(),
                        fd,
                    )
                };
                let Some(ref ret_te) = fdecl.ret else {
                    continue;
                };
                let ret_replaced = super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                let mut all_gens = imp_gens.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_replaced,
                    exp_ty,
                    &all_gens,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                for (p, at_opt) in fdecl.params.iter().skip(1).zip(arg_quick_tys.iter()) {
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(at) = *at_opt
                    {
                        self.sema.unify_type_expr(
                            pte, at, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                    }
                }
                let mut subst = SubstEnv {
                    types: inf_t,
                    consts: inf_c,
                    ..SubstEnv::default()
                };
                for gp in &imp_gens {
                    if let GenericParam::Type {
                        name,
                        default: Some(def_te),
                        ..
                    } = gp
                        && !subst.types.contains_key(name)
                    {
                        self.sema.push_subst(subst.clone());
                        let def_r = self.sema.resolve_type(def_te, imp_mod, None).ok();
                        self.sema.pop_subst();
                        if let Some(dt) = def_r {
                            subst.types.insert(name.clone(), dt);
                        }
                    }
                }
                if let TypeExprKind::Path {
                    segs: tsegs,
                    args: targs,
                } = &imp_target.kind
                    && let Some(raw_tgid) = self.sema.resolve_generic_type_path(tsegs, imp_mod)
                {
                    let eff_tgid = self.unwrap_generic_type_alias(raw_tgid);
                    let (gt_mod, gt_gens) = {
                        let gt = &self.sema.generic_types[eff_tgid.0 as usize];
                        (gt.mod_id, gt.generics.clone())
                    };
                    for (ta, gt_gp) in targs.iter().zip(gt_gens.iter()) {
                        if let (
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ps, args: pa },
                                ..
                            }),
                            GenericParam::Type {
                                default: Some(def_te),
                                ..
                            },
                        ) = (ta, gt_gp)
                            && ps.len() == 1
                            && pa.is_empty()
                            && !subst.types.contains_key(&ps[0])
                        {
                            self.sema.push_subst(subst.clone());
                            let def_r = self.sema.resolve_type(def_te, gt_mod, None).ok();
                            self.sema.pop_subst();
                            if let Some(dt) = def_r {
                                subst.types.insert(ps[0].clone(), dt);
                            }
                        }
                    }
                }
                self.sema
                    .bind_generic_trait_bound_args(&imp_gens, imp_mod, None, &mut subst);
                self.sema.push_subst(subst);
                let target_res = self.sema.resolve_type(&imp_target, imp_mod, None).ok();
                let mut args_compat = true;
                if let Some(tty) = target_res {
                    for (p, (a, at_opt)) in fdecl
                        .params
                        .iter()
                        .skip(1)
                        .zip(args.iter().zip(arg_quick_tys.iter()))
                    {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Ok(pt) = self.sema.resolve_type(pte, imp_mod, Some(tty))
                        {
                            if is_untyped_int_expr(a) {
                                if !self.sema.types.is_int(pt) {
                                    args_compat = false;
                                    break;
                                }
                            } else if super::ast_util::is_untyped_float_expr(a) {
                                if !self.sema.types.is_float(pt) {
                                    args_compat = false;
                                    break;
                                }
                            } else if let Some(at) = *at_opt
                                && at != TY_NEVER
                            {
                                let pt_d = self.sema.types.deref_inner(pt);
                                let at_d = self.sema.types.deref_inner(at);
                                let compat = pt == at
                                    || pt_d == Some(at)
                                    || at_d == Some(pt)
                                    || (pt_d.is_some() && pt_d == at_d)
                                    || matches!(
                                        self.sema.types.get(pt),
                                        TypeKind::Ref { inner, .. }
                                            if matches!(
                                                self.sema.types.get(*inner),
                                                TypeKind::Slice(_)
                                                    | TypeKind::Str
                                                    | TypeKind::DynTrait(_)
                                            )
                                    )
                                    || (matches!(self.sema.types.get(pt), TypeKind::Ptr { .. })
                                        && matches!(
                                            self.sema.types.get(at),
                                            TypeKind::Ptr { .. } | TypeKind::Ref { .. }
                                        ))
                                    || self.sema.core_trait_id("ops", "Deref").is_some_and(
                                        |dtid| {
                                            let ai = at_d.unwrap_or(at);
                                            self.sema
                                                .resolve_assoc_type(ai, Some(dtid), "Target")
                                                .is_some_and(|dt| dt == pt || pt_d == Some(dt))
                                        },
                                    );
                                if !compat {
                                    args_compat = false;
                                    break;
                                }
                            }
                        }
                    }
                }
                let ret_compat = if let Some(tty) = target_res
                    && !crate::rust::sema::type_expr_has_impl_trait(&ret_replaced)
                {
                    if let Ok(rty) = self.sema.resolve_type(&ret_replaced, imp_mod, Some(tty)) {
                        let rty_d = self.sema.types.deref_inner(rty);
                        let exp_d = self.sema.types.deref_inner(exp_ty);
                        rty == exp_ty
                            || rty_d == Some(exp_ty)
                            || exp_d == Some(rty)
                            || (rty_d.is_some() && rty_d == exp_d)
                            || matches!(
                                (self.sema.types.get(rty), self.sema.types.get(exp_ty)),
                                (TypeKind::Ptr { .. }, TypeKind::Ptr { .. })
                                    | (TypeKind::Ref { .. }, TypeKind::Ptr { .. })
                            )
                            || matches!(
                                self.sema.types.get(exp_ty),
                                TypeKind::Ref { inner, .. }
                                    if matches!(
                                        self.sema.types.get(*inner),
                                        TypeKind::Slice(_)
                                            | TypeKind::Str
                                            | TypeKind::DynTrait(_)
                                    )
                            )
                            || self.sema.box_inner_ty(exp_ty).is_some_and(|bi| {
                                matches!(
                                    self.sema.types.get(bi),
                                    TypeKind::DynTrait(_) | TypeKind::Slice(_)
                                ) && self.sema.box_inner_ty(rty).is_some()
                            })
                    } else {
                        false
                    }
                } else {
                    true
                };
                self.sema.pop_subst();
                if !args_compat || !ret_compat {
                    continue;
                }
                if let Some(tty) = target_res {
                    if matched_ty.is_some_and(|prev| prev != tty) {
                        ambiguous = true;
                        break;
                    }
                    matched_ty = Some(tty);
                }
            }
            if !ambiguous && let Some(tty) = matched_ty {
                recv_exp = Some(tty);
            }
            if recv_exp.is_none() {
                let mut tr_matched: Option<TypeId> = None;
                let mut tr_ambig = false;
                let n_traits = self.sema.traits.len();
                let self_param_te = TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: vec![String::from("__RevSelf")],
                        args: Vec::new(),
                    },
                    span,
                };
                for tid_i in 0..n_traits {
                    let (tr_mod, tr_gens, fdecl) = {
                        let tr = &self.sema.traits[tid_i];
                        let Some(fd) = tr.decl.items.iter().find_map(|it| match it {
                            TraitItem::Fn(f)
                                if f.name == method
                                    && f.params.len() == args.len() + 1
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) =>
                            {
                                Some(f.clone())
                            }
                            _ => None,
                        }) else {
                            continue;
                        };
                        (tr.mod_id, tr.decl.generics.clone(), fd)
                    };
                    let Some(ref ret_te) = fdecl.ret else {
                        continue;
                    };
                    if !super::ast_util::type_expr_mentions_ident(ret_te, "Self") {
                        continue;
                    }
                    let ret_replaced =
                        super::ast_util::replace_self_type_expr(ret_te, &self_param_te);
                    let mut all_gens = vec![GenericParam::Type {
                        name: String::from("__RevSelf"),
                        trait_bounds: Vec::new(),
                        trait_bound_args: Vec::new(),
                        assoc_bounds: Vec::new(),
                        fn_bound: None,
                        default: None,
                        span,
                    }];
                    all_gens.extend(tr_gens);
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_replaced,
                        exp_ty,
                        &all_gens,
                        &mut inf_t,
                        &mut inf_c,
                        tr_mod,
                        None,
                    );
                    if let Some(&tty) = inf_t.get("__RevSelf")
                        && !self.sema.types.is_unsized(tty)
                    {
                        if tr_matched.is_some_and(|prev| prev != tty) {
                            tr_ambig = true;
                            break;
                        }
                        tr_matched = Some(tty);
                    }
                }
                if !tr_ambig && let Some(tty) = tr_matched {
                    recv_exp = Some(tty);
                }
            }
        }
        if recv_exp.is_none()
            && !args.is_empty()
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &receiver.kind
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: cta,
            } = &callee.kind
            && segs.len() >= 2
            && parent_ty_args.is_empty()
            && cta.is_empty()
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && self.expr_has_unbound_generic_ret(receiver)
        {
            let eff_gid = self.unwrap_generic_type_alias(raw_gid);
            let ctor_name = segs[segs.len() - 1].as_str();
            let (gt_mod, gt_gens) = {
                let gt = &self.sema.generic_types[eff_gid.0 as usize];
                (gt.mod_id, gt.generics.clone())
            };
            let mut gt_types: BTreeMap<String, TypeId> = BTreeMap::new();
            let mut gt_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
            self.sema.sync_generic_impl_index();
            let collect_gi = |name: &str| -> Vec<usize> {
                self.sema
                    .generic_impl_method_index
                    .get(name)
                    .map(|v| {
                        let mut seen = Vec::new();
                        for &(gi, _) in v {
                            if !seen.contains(&gi) {
                                seen.push(gi);
                            }
                        }
                        seen
                    })
                    .unwrap_or_default()
            };
            let ctor_gis = collect_gi(ctor_name);
            let meth_gis = collect_gi(method);
            let mut absorb = |gis: &[usize],
                              fn_name: &str,
                              expect_self: bool,
                              call_args: &[Expr],
                              exp_ret: Option<TypeId>|
             -> usize {
                let mut added = 0usize;
                for &gi in gis {
                    let (imp_mod, imp_gens, imp_target, fdecl) = {
                        let imp = &self.sema.generic_impls[gi];
                        let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                            continue;
                        };
                        if self
                            .sema
                            .resolve_generic_type_path(tsegs, imp.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(eff_gid)
                        {
                            continue;
                        }
                        let want_len = call_args.len() + usize::from(expect_self);
                        let Some(fd) = imp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(f)
                                if f.name == fn_name
                                    && f.params.len() == want_len
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) == expect_self =>
                            {
                                Some(f.clone())
                            }
                            _ => None,
                        }) else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            fd,
                        )
                    };
                    let mut all_gens = imp_gens.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    if let Some(exp_ty) = exp_ret
                        && let Some(ref ret_te) = fdecl.ret
                    {
                        let ret_rep = super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                        self.sema.unify_type_expr(
                            &ret_rep, exp_ty, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                    }
                    let skip_n = usize::from(expect_self);
                    for (p, a) in fdecl.params.iter().skip(skip_n).zip(call_args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(at) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte, at, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                    let mut subst = SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema
                        .bind_generic_trait_bound_args(&imp_gens, imp_mod, None, &mut subst);
                    if let TypeExprKind::Path { args: targs, .. } = &imp_target.kind {
                        for (ta, gp) in targs.iter().zip(gt_gens.iter()) {
                            match (ta, gp) {
                                (GenericArg::Type(te), GenericParam::Type { name, .. })
                                    if !gt_types.contains_key(name) =>
                                {
                                    self.sema.push_subst(subst.clone());
                                    let r = self.sema.resolve_type(te, imp_mod, None).ok();
                                    self.sema.pop_subst();
                                    if let Some(ty) = r {
                                        gt_types.insert(name.clone(), ty);
                                        added += 1;
                                    }
                                }
                                (GenericArg::Const(ce), GenericParam::Const { name, .. })
                                    if !gt_consts.contains_key(name) =>
                                {
                                    self.sema.push_subst(subst.clone());
                                    let r = self.sema.eval_const_expr(ce, None, imp_mod, None).ok();
                                    self.sema.pop_subst();
                                    if let Some((cv, cty)) = r
                                        && let Some(iv) = cv.as_i128()
                                    {
                                        gt_consts.insert(name.clone(), (iv, cty));
                                        added += 1;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                added
            };
            absorb(&ctor_gis, ctor_name, false, cargs, None);
            let meth_bound_any = absorb(&meth_gis, method, true, args, expected) > 0;
            let mut gt_subst = SubstEnv {
                types: gt_types,
                consts: gt_consts,
                ..SubstEnv::default()
            };
            if meth_bound_any {
                for gp in &gt_gens {
                    if let GenericParam::Type {
                        name,
                        default: Some(def_te),
                        ..
                    } = gp
                        && !gt_subst.types.contains_key(name)
                    {
                        self.sema.push_subst(gt_subst.clone());
                        let r = self.sema.resolve_type(def_te, gt_mod, None).ok();
                        self.sema.pop_subst();
                        if let Some(dt) = r {
                            gt_subst.types.insert(name.clone(), dt);
                        }
                    }
                }
            }
            let mut mono_args = Vec::new();
            let mut complete = meth_bound_any && !gt_gens.is_empty();
            for gp in &gt_gens {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&ty) = gt_subst.types.get(name) {
                            mono_args.push(MonoArg::Type(ty));
                        } else {
                            complete = false;
                            break;
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(iv, _)) = gt_subst.consts.get(name) {
                            mono_args.push(MonoArg::Const(iv));
                        } else {
                            complete = false;
                            break;
                        }
                    }
                }
            }
            if complete
                && let Ok(tty) =
                    self.sema
                        .instantiate_generic_type_mono(eff_gid, mono_args, receiver.span)
            {
                recv_exp = Some(tty);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "as_array" | "as_array_mut" | "as_mut_array")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let TypeKind::Ref { mutable, inner } = *self.sema.types.get(sv.fields[0].ty)
            && let TypeKind::Array { elem, .. } = *self.sema.types.get(inner)
        {
            let sl = self.sema.types.intern_slice(elem);
            recv_exp = Some(self.sema.types.intern_ref(mutable, sl));
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "unwrap"
                    | "expect"
                    | "ok"
                    | "optional"
                    | "ok_or"
                    | "ok_or_else"
                    | "ok_or_raise"
                    | "unwrap_or"
                    | "unwrap_or_else"
                    | "unwrap_or_default"
            )
            && let Some(exp_ty) = expected
                .or_else(|| {
                    matches!(
                        method,
                        "ok" | "optional" | "ok_or" | "ok_or_else" | "ok_or_raise"
                    )
                    .then_some(self.try_ok_hint)
                    .flatten()
                })
                .or_else(|| {
                    (method == "unwrap_or"
                        && args.len() == 1
                        && !is_untyped_int_expr(&args[0])
                        && !super::ast_util::is_untyped_float_expr(&args[0]))
                    .then(|| self.quick_infer_expr_ty(&args[0]))
                    .flatten()
                    .filter(|&t| {
                        is_bare_none_path(receiver)
                            || !self.sema.types.deref_inner(t).is_some_and(|inner| {
                                matches!(self.sema.types.get(inner), TypeKind::Array { .. })
                                    || self.sema.core_trait_id("ops", "Deref").is_some_and(|dtid| {
                                        self.sema
                                            .resolve_assoc_type(inner, Some(dtid), "Target")
                                            .is_some()
                                    })
                            })
                    })
                })
                .or_else(|| {
                    if method == "unwrap_or_else"
                        && args.len() == 1
                        && let ExprKind::Closure {
                            params: cp,
                            body: cb,
                            ..
                        } = &args[0].kind
                        && cp.is_empty()
                    {
                        self.quick_infer_expr_ty(cb).filter(|&t| t != TY_NEVER)
                    } else if method == "unwrap_or_else"
                        && args.len() == 1
                        && let Some(ft) = self.quick_infer_expr_ty(&args[0])
                        && let TypeKind::FnPtr(fp) = self.sema.types.get(ft)
                        && fp.params.is_empty()
                    {
                        Some(fp.ret)
                    } else {
                        None
                    }
                })
            && !(matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, .. } if rm == "or_else"
            ) && !matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise"))
            && !matches!(
                &receiver.kind,
                ExprKind::Call { callee, .. }
                    if matches!(
                        &callee.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args }
                            if segs.len() >= 2
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("from")
                                && segs[segs.len() - 2].as_str() == "Result"
                    )
            )
            && (self.expr_has_unbound_generic_ret(receiver)
                || (method == "unwrap_or_else" && matches!(&receiver.kind, ExprKind::Try(_)))
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: inner_m, .. }
                        if matches!(
                            inner_m.as_str(),
                            "try_into"
                                | "parse"
                                | "map"
                                | "find_map"
                                | "and_then"
                                | "filter"
                                | "inspect"
                                | "inspect_err"
                                | "get"
                                | "get_mut"
                                | "as_array"
                                | "as_array_mut"
                                | "as_mut_array"
                                | "first_chunk"
                                | "last_chunk"
                                | "first_chunk_mut"
                                | "last_chunk_mut"
                                | "split_first_chunk"
                                | "split_first_chunk_mut"
                                | "split_last_chunk"
                                | "split_last_chunk_mut"
                                | "downcast"
                                | "downcast_ref"
                                | "downcast_mut"
                        )
                )
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall {
                        method: inner_m,
                        args: inner_args,
                        ..
                    } if inner_m == "try_with"
                        && inner_args.len() == 1
                        && matches!(inner_args[0].kind, ExprKind::Path { .. })
                )
                || (method == "optional"
                    && matches!(
                        &receiver.kind,
                        ExprKind::MethodCall {
                            args: inner_args,
                            ..
                        }
                        | ExprKind::Call {
                            args: inner_args,
                            ..
                        } if inner_args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                    ))
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall {
                        args: inner_args,
                        ..
                    }
                    | ExprKind::Call {
                        args: inner_args,
                        ..
                    } if inner_args.iter().any(super::ast_util::expr_has_untyped_num_lit)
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
                                    && !(segs.last().map(String::as_str) == Some("from")
                                        && segs[segs.len() - 2].as_str() == "Result")
                        ) && (expr_needs_inference_hint(receiver)
                            || matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.len() >= 2
                                        && segs.last().map(String::as_str) == Some("from")
                                        && segs[segs.len() - 2].as_str() == "Option"
                            ))
                ))
        {
            let is_opt_recv = !matches!(method, "ok" | "optional")
                && (self.receiver_is_option_like(receiver)
                    || (method == "unwrap_or_else"
                        && args.len() == 1
                        && matches!(&args[0].kind, ExprKind::Closure { params, .. } if params.is_empty())));
            let opt_inner_exp =
                if matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise") && expected.is_some() {
                    if let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
                        && let Some(ok_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    {
                        ok_v.fields[0].ty
                    } else {
                        exp_ty
                    }
                } else {
                    exp_ty
                };
            if (is_opt_recv || matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise"))
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(opt_inner_exp)],
                    span,
                )
            {
                recv_exp = Some(ot);
            } else if let Some(res_gid) = self.sema.core_result_gid() {
                let ok_ty_opt = if method == "ok" {
                    if expected.is_none() {
                        Some(exp_ty)
                    } else {
                        match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Some" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        }
                    }
                } else if method == "optional" {
                    if expected.is_none() {
                        match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(oet) => oet
                                .variants
                                .iter()
                                .find(|ov| ov.name == "Some" && ov.fields.len() == 1)
                                .map(|ov| ov.fields[0].ty),
                            _ => None,
                        }
                    } else {
                        match self.sema.types.get(exp_ty).clone() {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .and_then(|v| match self.sema.types.get(v.fields[0].ty) {
                                    TypeKind::Enum(oet) => oet
                                        .variants
                                        .iter()
                                        .find(|ov| ov.name == "Some" && ov.fields.len() == 1)
                                        .map(|ov| ov.fields[0].ty),
                                    _ => None,
                                }),
                            _ => None,
                        }
                    }
                } else {
                    Some(exp_ty)
                };
                if let Some(ok_ty) = ok_ty_opt {
                    if matches!(
                        &receiver.kind,
                        ExprKind::If { .. }
                            | ExprKind::IfLet { .. }
                            | ExprKind::Match { .. }
                            | ExprKind::Block { .. }
                            | ExprKind::Loop { .. }
                    ) {
                        // Leave `recv_exp` unset so branch inference determines `Result<T, E>`
                        // directly instead of fabricating `TryFromSliceError`.
                    } else if matches!(
                        &receiver.kind,
                        ExprKind::MethodCall { method: rm, .. } if rm == "map_err"
                    ) || (matches!(method, "unwrap" | "expect")
                        && matches!(
                            &receiver.kind,
                            ExprKind::MethodCall {
                                args: inner_args,
                                ..
                            }
                            | ExprKind::Call {
                                args: inner_args,
                                ..
                            } if inner_args.iter().any(super::ast_util::expr_has_untyped_num_lit)
                        ))
                    {
                        map_recv_try_ok = Some(ok_ty);
                    } else if match &receiver.kind {
                        ExprKind::MethodCall { args: rargs, .. }
                        | ExprKind::Call { args: rargs, .. } => rargs
                            .iter()
                            .any(|a| matches!(a.kind, ExprKind::Closure { .. })),
                        _ => false,
                    } {
                        // Propagate `Ok` hint without fabricating `E` so closure-taking methods
                        // like `map` / `inspect_err` / `commit_if_ok` keep their real `E`.
                        map_recv_try_ok = Some(ok_ty);
                    } else if let ExprKind::MethodCall {
                        method: rm,
                        ty_args: rta,
                        args: rargs,
                        ..
                    } = &receiver.kind
                        && rm == "collect"
                        && rargs.is_empty()
                        && rta.len() == 1
                        && let GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: ret_args,
                                },
                            ..
                        }) = &rta[0]
                        && rsegs.last().map(String::as_str) == Some("Result")
                        && (matches!(
                            ret_args.as_slice(),
                            [_, GenericArg::Type(err_te)] if super::type_expr_has_infer(err_te)
                        ) || (ret_args.len() == 1
                            && self
                                .sema
                                .resolve_generic_type_path(rsegs, self.mod_id)
                                .is_some_and(|agid| {
                                    Some(self.unwrap_generic_type_alias(agid))
                                        == self.sema.core_result_gid()
                                })))
                    {
                        // Leave `recv_exp` unset so `.collect::<Result<_, _>>()` or a 1-arg
                        // `Result` alias (e.g. `gix_error::Result<Vec<_>>`) keeps its real `E`
                        // instead of fabricating `TryFromSliceError`.
                    } else {
                        let err_ty = if let ExprKind::Call { callee, args } = &receiver.kind
                            && args.len() == 1
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && segs.last().map(String::as_str) == Some("Err")
                            && let Some(et) = self.quick_infer_expr_ty(&args[0])
                        {
                            et
                        } else if let ExprKind::MethodCall {
                            method: rm,
                            ty_args: rta,
                            args: rargs,
                            ..
                        } = &receiver.kind
                            && rm == "collect"
                            && rargs.is_empty()
                            && rta.len() == 1
                            && let GenericArg::Type(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: rsegs,
                                        args: ret_args,
                                    },
                                ..
                            }) = &rta[0]
                            && rsegs.last().map(String::as_str) == Some("Result")
                            && ret_args.len() == 2
                            && let GenericArg::Type(err_te) = &ret_args[1]
                            && !super::type_expr_has_infer(err_te)
                            && let Ok(explicit_err) =
                                self.sema.resolve_type(err_te, self.mod_id, self.self_ty)
                        {
                            explicit_err
                        } else if let ExprKind::MethodCall {
                            method: rm,
                            args: rargs,
                            ..
                        } = &receiver.kind
                            && rm == "pipe"
                            && rargs.len() == 1
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &rargs[0].kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                            && let tpl = self.sema.generic_fns[gfid.0 as usize].clone()
                            && let Some(ret_te) = &tpl.decl.ret
                            && let TypeExprKind::Path {
                                segs: rsegs,
                                args: ret_args,
                            } = &ret_te.kind
                            && rsegs.last().map(String::as_str) == Some("Result")
                            && ret_args.len() == 2
                            && let (GenericArg::Type(ok_te), GenericArg::Type(err_te)) =
                                (&ret_args[0], &ret_args[1])
                            && let Some(resolved_err) = {
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                self.sema.unify_type_expr(
                                    ok_te,
                                    ok_ty,
                                    &tpl.decl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                                self.try_resolve_under(
                                    err_te, tpl.mod_id, None, None, &inf_t, &inf_c,
                                )
                            }
                        {
                            resolved_err
                        } else {
                            self.sema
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
                                .unwrap_or(TY_UNIT)
                        };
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
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            )
            && let Some(exp_ty) = expected
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, .. } if rm == "or_else"
            )
        {
            map_recv_try_ok = Some(exp_ty);
        }
        if recv_exp.is_none()
            && matches!(method, "inspect" | "inspect_err")
            && args.len() == 1
            && ty_args.is_empty()
        {
            if let Some(exp_ty) = expected {
                recv_exp = Some(exp_ty);
            } else if map_recv_try_ok.is_none() {
                map_recv_try_ok = self.try_ok_hint;
            }
        } else if recv_exp.is_none()
            && method == "or_raise"
            && args.len() == 1
            && ty_args.is_empty()
            && map_recv_try_ok.is_none()
        {
            map_recv_try_ok = self.try_ok_hint;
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
            && matches!(method, "or" | "or_else")
            && args.len() == 1
            && let Some(exp_ty) = expected
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
        {
            let recv_is_map_result_ctor = matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "map"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                if parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                        )
            );
            let alt_opt = if recv_is_map_result_ctor {
                if method == "or" {
                    self.quick_infer_expr_ty(&args[0])
                } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                    self.quick_infer_expr_ty(body)
                } else {
                    None
                }
                .filter(|&ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                })
            } else {
                None
            };
            recv_exp = alt_opt.or(Some(exp_ty));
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
            } else if let Some(ft) = self.quick_infer_expr_ty(&args[0])
                && let TypeKind::FnPtr(fp) = self.sema.types.get(ft)
            {
                let ret = fp.ret;
                self.sema
                    .mono_type_origin
                    .get(&ret)
                    .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                    .then_some(ret)
            } else {
                None
            };
            if cand.is_some() {
                recv_exp = cand;
            }
        }
        if recv_exp.is_none()
            && method == "to_owned"
            && args.is_empty()
            && ty_args.is_empty()
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(exp_ty) = expected
            && let Some(elem) = self.sema.vec_elem_ty(exp_ty)
            && !self.sema.types.is_unsized(elem)
        {
            let sl = self.sema.types.intern_slice(elem);
            recv_exp = Some(self.sema.types.intern_ref(false, sl));
        }
        if recv_exp.is_none()
            && matches!(method, "map_or" | "map_or_else")
            && args.len() == 2
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[1].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: cname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            let from_exp_ctor = expected.and_then(|exp_ty| {
                if let ExprKind::Tuple(tes) = &cbody.kind
                    && let TypeKind::Tuple(tt) = self.sema.types.get(exp_ty).clone()
                    && tes.len() == tt.elems.len()
                {
                    for (te, &et) in tes.iter().zip(tt.elems.iter()) {
                        if let Some(t) = self.unwrap_var_use(te, cname, et) {
                            return Some(t);
                        }
                    }
                }
                let ExprKind::Call {
                    callee: ccal,
                    args: cargs,
                } = &cbody.kind
                else {
                    return None;
                };
                let ExprKind::Path { segs: csegs, .. } = &ccal.kind else {
                    return None;
                };
                let vname = csegs.last()?;
                match self.sema.types.get(exp_ty).clone() {
                    TypeKind::Enum(en) => {
                        let v = en.variants.iter().find(|v| v.name == *vname)?;
                        for (ca, vf) in cargs.iter().zip(v.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(ca, cname, vf.ty) {
                                return Some(t);
                            }
                        }
                        None
                    }
                    TypeKind::Struct(st) if st.is_tuple && st.name == *vname => {
                        for (ca, sf) in cargs.iter().zip(st.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(ca, cname, sf.ty) {
                                return Some(t);
                            }
                        }
                        None
                    }
                    _ => None,
                }
            });
            if let Some(pt) = from_exp_ctor.or_else(|| self.scan_expr_for_var_hint(cname, cbody))
                && !self.sema.types.is_unsized(pt)
            {
                if self.receiver_is_option_like(receiver)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(pt)],
                        span,
                    )
                {
                    recv_exp = Some(ot);
                } else if !self.receiver_is_option_like(receiver)
                    && let Some(res_gid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(pt), MonoArg::Type(TY_UNIT)],
                        span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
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
            && !(matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "and_then"
                        && rargs.len() == 1
                        && matches!(&rargs[0].kind, ExprKind::Closure { .. })
            ) && !self.expr_has_unbound_generic_ret(receiver))
        {
            let cbody_is_option = method == "and_then" && {
                let mark = self.hint_env.len();
                self.hint_env.push((cname.clone(), Some(pt)));
                let is_opt = self.quick_infer_expr_ty(cbody).is_some_and(|ct| {
                    self.sema
                        .mono_type_origin
                        .get(&ct)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                });
                self.hint_env.truncate(mark);
                is_opt
            };
            if (self.receiver_is_option_like(receiver)
                || cbody_is_option
                || expected.is_some_and(|et| {
                    self.sema
                        .mono_type_origin
                        .get(&et)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                }))
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(ot) =
                    self.sema
                        .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(pt)], span)
            {
                recv_exp = Some(ot);
            } else if !self.receiver_is_option_like(receiver)
                && !cbody_is_option
                && let Some(et) = expected
                && let Some(err_ty) = match self.sema.types.get(et) {
                    TypeKind::Enum(en) => en
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(pt), MonoArg::Type(err_ty)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver) || expr_needs_inference_hint(receiver))
            && let ExprKind::QualifiedPath {
                self_ty: qself,
                trait_path: qtrait,
                item: qitem,
                ty_args: qta,
                ..
            } = &args[0].kind
            && qta.is_empty()
            && let Ok(concrete) = self.sema.resolve_type(qself, self.mod_id, self.self_ty)
        {
            let req_tid = qtrait
                .as_deref()
                .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
            let param0_ty = if req_tid.is_none()
                && let Some(fid) = self.sema.get_inherent_method(concrete, qitem)
                && self.sema.fn_sigs[fid.0 as usize].params.len() == 1
            {
                Some(self.sema.fn_sigs[fid.0 as usize].params[0])
            } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                .sema
                .find_trait_impl_method(concrete, qitem, req_tid)
                .or_else(|| {
                    req_tid
                        .is_none()
                        .then(|| self.sema.find_generic_impl_method(concrete, qitem))
                        .flatten()
                })
                && fdecl.params.len() == 1
                && let FnParam::Typed { ty: p0_te, .. } = &fdecl.params[0]
            {
                self.sema.push_subst(imp_subst);
                let pt = self.sema.resolve_type(p0_te, fn_mod, Some(concrete)).ok();
                self.sema.pop_subst();
                pt
            } else {
                None
            };
            if let Some(p0) = param0_ty
                && self.receiver_is_option_like(receiver)
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(p0)], span)
                    .ok();
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "and_then")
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
            let param0_ty = if segs.len() == 1
                && let Some((_, lty)) = self.lookup_local(&segs[0])
            {
                self.sema
                    .closures
                    .get(&lty)
                    .and_then(|ci| (ci.params.len() == 1).then(|| ci.params[0]))
                    .or_else(|| match self.sema.types.get(lty) {
                        TypeKind::FnPtr(fp) if fp.params.len() == 1 => Some(fp.params[0]),
                        _ => None,
                    })
            } else if let Some((enum_ty, v_idx)) =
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
            } else if segs.len() >= 2
                && let Some(owner_ty) =
                    self.sema
                        .resolve_type_path(&segs[..segs.len() - 1], self.mod_id, self.self_ty)
                && let Some(p0) = self
                    .sema
                    .get_inherent_method(owner_ty, segs.last().unwrap())
                    .and_then(|fid| {
                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                        (ps.len() == 1).then(|| ps[0])
                    })
                    .or_else(|| {
                        let mname = segs.last().unwrap().as_str();
                        let (imp_idx, imp_subst, fdecl, _, fn_mod, _) =
                            self.sema.find_trait_impl_method(owner_ty, mname, None)?;
                        if let Some(tid) = self.sema.trait_impls[imp_idx].trait_id
                            && !self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                        {
                            self.sema.sync_trait_impl_index();
                            let cands = self.sema.collect_trait_impl_candidates(tid, owner_ty);
                            let mut matches = 0usize;
                            for cidx in cands {
                                let (rt, imod, blk) = {
                                    let ci = &self.sema.trait_impls[cidx];
                                    (
                                        ci.resolved_target,
                                        ci.mod_id,
                                        alloc::rc::Rc::clone(&ci.block),
                                    )
                                };
                                if rt == Some(owner_ty)
                                    || (rt.is_none()
                                        && self
                                            .sema
                                            .match_impl_target(
                                                &blk.generics,
                                                &blk.target,
                                                owner_ty,
                                                imod,
                                            )
                                            .is_some())
                                {
                                    matches += 1;
                                    if matches > 1 {
                                        return None;
                                    }
                                }
                            }
                        }
                        (fdecl.params.len() == 1).then_some(())?;
                        let FnParam::Typed { ty: p0_te, .. } = &fdecl.params[0] else {
                            return None;
                        };
                        self.sema.push_subst(imp_subst);
                        let pt = self.sema.resolve_type(p0_te, fn_mod, Some(owner_ty)).ok();
                        self.sema.pop_subst();
                        pt
                    })
            {
                Some(p0)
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
                    } else if let Some((egid, v_idx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&ok_ty)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(egid))
                        && let TypeKind::Enum(ok_et) = self.sema.types.get(ok_ty)
                        && let Some(var) = ok_et.variants.get(v_idx)
                        && var.fields.len() == 1
                    {
                        Some(var.fields[0].ty)
                    } else if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&ok_ty)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(gid))
                        && let TypeKind::Struct(st) = self.sema.types.get(ok_ty)
                        && st.is_tuple
                        && st.fields.len() == 1
                    {
                        Some(st.fields[0].ty)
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
                            && expected.is_some()
                            && ev.fields[0].ty != TY_UNIT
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
                            .any(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            map_recv_try_ok = Some(p0);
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
            && let Some(exp_ty) = expected
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Tuple {
                elems: map_pats,
                rest_pos: None,
            } = &cparams[0].pat.kind
            && !map_pats.is_empty()
            && let Some(ret_slot) = map_pats.iter().position(|p| {
                matches!(&p.kind, PatKind::Ident { name, subpat: None, .. } if super::ast_util::is_var_path(cbody, name))
            })
            && let ExprKind::MethodCall {
                receiver: inner_iter,
                method: inner_m,
                args: inner_args,
                ..
            } = &receiver.kind
            && inner_m == "try_fold"
            && inner_args.len() == 2
            && let ExprKind::Tuple(init_es) = &inner_args[0].kind
            && init_es.len() == map_pats.len()
            && let ExprKind::Closure {
                params: tf_params,
                body: tf_body,
                ..
            } = &inner_args[1].kind
            && tf_params.len() == 2
            && let PatKind::Tuple {
                elems: tf_acc_pats,
                rest_pos: None,
            } = &tf_params[0].pat.kind
            && tf_acc_pats.len() == map_pats.len()
            && let TypeKind::Enum(exp_et) = self.sema.types.get(exp_ty).clone()
        {
            let ok_err = exp_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                .and_then(|okv| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|errv| (okv.fields[0].ty, Some(errv.fields[0].ty)))
                })
                .or_else(|| {
                    exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|sv| (sv.fields[0].ty, None))
                });
            if let Some((ok_slot_ty, err_ty_opt)) = ok_err {
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(&tf_acc_pats[ret_slot], ok_slot_ty, "");
                if let Some(iter_ty) = self.quick_infer_expr_ty(inner_iter)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                    && let Some(item_ty) = self
                        .sema
                        .resolve_assoc_type(iter_ty, Some(iter_tid), "Item")
                {
                    self.push_pat_hint_bindings(&tf_params[1].pat, item_ty, "");
                }
                let mut acc_tys = Vec::with_capacity(init_es.len());
                let mut all_ok = true;
                for (j, (ie, ap)) in init_es.iter().zip(tf_acc_pats.iter()).enumerate() {
                    if j == ret_slot {
                        acc_tys.push(ok_slot_ty);
                    } else if let Some(qt) = self.quick_infer_expr_ty(ie) {
                        acc_tys.push(qt);
                    } else if let PatKind::Ident {
                        name: aname,
                        subpat: None,
                        ..
                    } = &ap.kind
                        && let Some(ht) = self.scan_expr_for_var_hint(aname, tf_body)
                    {
                        acc_tys.push(ht);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                self.hint_env.truncate(mark);
                if all_ok {
                    let acc_tup = self.sema.types.intern_tuple(acc_tys);
                    if let Some(err_ty) = err_ty_opt {
                        if let Some(rgid) = self.sema.core_result_gid()
                            && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(acc_tup), MonoArg::Type(err_ty)],
                                span,
                            )
                        {
                            recv_exp = Some(rty);
                        }
                    } else if let Some(ogid) = self.sema.core_option_gid()
                        && let Ok(oty) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(acc_tup)],
                            span,
                        )
                    {
                        recv_exp = Some(oty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && matches!(method, "map" | "filter_map" | "flat_map" | "for_each")
            && args.len() == 1
            && let ExprKind::Range {
                start,
                end,
                inclusive,
            } = &receiver.kind
            && (start.as_deref().is_some_and(is_untyped_int_expr)
                || end.as_deref().is_some_and(is_untyped_int_expr))
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: ata,
            } = &args[0].kind
            && parent_ty_args.is_empty()
            && ata.is_empty()
            && let Some(arg_int_ty) = (if segs.len() == 1
                && let Some((_, lty)) = self.lookup_local(&segs[0])
            {
                self.sema
                    .closures
                    .get(&lty)
                    .and_then(|ci| (ci.params.len() == 1).then(|| ci.params[0]))
                    .or_else(|| match self.sema.types.get(lty) {
                        TypeKind::FnPtr(fp) if fp.params.len() == 1 => Some(fp.params[0]),
                        _ => None,
                    })
            } else {
                self.sema
                    .resolve_fn_path(segs, self.mod_id, self.self_ty)
                    .and_then(|fid| {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        (sig.params.len() == 1).then(|| sig.params[0])
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .and_then(|ty| match self.sema.types.get(ty) {
                                TypeKind::Struct(st)
                                    if st.fields.len() == 1 && st.fields[0].name == "0" =>
                                {
                                    Some(st.fields[0].ty)
                                }
                                _ => None,
                            })
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et) if et.variants[vidx].fields.len() == 1 => {
                                    Some(et.variants[vidx].fields[0].ty)
                                }
                                _ => None,
                            })
                    })
            })
            .filter(|&t| self.sema.types.is_int(t))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
        {
            let rname = match (start.is_some(), end.is_some(), *inclusive) {
                (true, true, false) => Some("Range"),
                (true, true, true) => Some("RangeInclusive"),
                (true, false, false) => Some("RangeFrom"),
                _ => None,
            };
            if let Some(rn) = rname
                && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rn)
                && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(arg_int_ty)],
                    receiver.span,
                )
            {
                recv_exp = Some(rty);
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
                method: inner_m,
                ..
            } = &receiver.kind
            && !matches!(
                inner_m.as_str(),
                "fold"
                    | "try_fold"
                    | "reduce"
                    | "try_reduce"
                    | "try_for_each"
                    | "tuples"
                    | "tuple_combinations"
                    | "tuple_windows"
            )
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
            && method == "flat_map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(in_ty) = self.scan_expr_for_var_hint(pname, cbody)
            && !self.sema.types.is_unsized(in_ty)
            && let Some(opt_inner) = {
                if let TypeKind::Enum(et) = self.sema.types.get(exp_ty) {
                    et.variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty)
                } else {
                    Some(exp_ty)
                }
            }
            && let Some((wgid, wmargs)) = self.sema.mono_type_origin.get(&opt_inner).cloned()
            && wmargs.len() == 1
            && let Ok(wty) = self.sema.instantiate_generic_type_mono(
                wgid,
                vec![MonoArg::Type(in_ty)],
                receiver.span,
            )
        {
            recv_exp = Some(wty);
        }
        if recv_exp.is_none()
            && method == "and_then"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let Some((wgid, wmargs)) = self.sema.mono_type_origin.get(&sv.fields[0].ty).cloned()
            && wmargs.len() == 1
            && let MonoArg::Type(inner_out) = wmargs[0]
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let ExprKind::MethodCall {
                receiver: inner_r,
                method: inner_m,
                args: inner_args,
                ..
            } = &cbody.kind
            && super::is_var_path(inner_r, pname)
            && matches!(inner_m.as_str(), "flat_map" | "map")
            && inner_args.len() == 1
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpta,
                ty_args: fta,
            } = &inner_args[0].kind
            && fsegs.len() >= 2
            && fpta.is_empty()
            && fta.is_empty()
            && let Some((igid, imargs)) = self.sema.mono_type_origin.get(&inner_out).cloned()
            && self.sema.generic_types[igid.0 as usize].name == fsegs[fsegs.len() - 2]
            && imargs.len() == 1
            && let MonoArg::Type(elem_in) = imargs[0]
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(wty) = self.sema.instantiate_generic_type_mono(
                wgid,
                vec![MonoArg::Type(elem_in)],
                receiver.span,
            )
            && let Ok(opt_wty) = self.sema.instantiate_generic_type_mono(
                opt_gid,
                vec![MonoArg::Type(wty)],
                receiver.span,
            )
        {
            recv_exp = Some(opt_wty);
        }
        if recv_exp.is_none()
            && matches!(
                method,
                "any"
                    | "all"
                    | "for_each"
                    | "map"
                    | "filter"
                    | "find"
                    | "position"
                    | "try_for_each"
                    | "flat_map"
                    | "filter_map"
            )
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams, ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let ExprKind::MethodCall {
                receiver: slice_expr,
                method: inner_m,
                ty_args: inner_ta,
                args: inner_args,
            } = &receiver.kind
            && inner_m == "array_windows"
            && inner_ta.is_empty()
            && inner_args.is_empty()
            && let Some(slice_ty) = self.quick_infer_expr_ty(slice_expr)
        {
            let mut pat = &cparams[0].pat;
            while let PatKind::Ref { inner, .. } = &pat.kind {
                pat = inner.as_ref();
            }
            if let PatKind::Slice {
                prefix,
                rest: None,
                suffix,
            } = &pat.kind
                && !(prefix.is_empty() && suffix.is_empty())
            {
                let elem_ty = self.sema.vec_elem_ty(slice_ty).or_else(|| {
                    let inner = self.sema.types.deref_inner(slice_ty).unwrap_or(slice_ty);
                    match self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    }
                });
                let aw_segs = [
                    String::new(),
                    String::from("core"),
                    String::from("slice"),
                    String::from("ArrayWindows"),
                ];
                if let Some(et) = elem_ty
                    && let Some(aw_gid) = self.sema.resolve_generic_type_path(&aw_segs, self.mod_id)
                    && let Ok(awt) = self.sema.instantiate_generic_type_mono(
                        aw_gid,
                        vec![
                            MonoArg::Type(et),
                            MonoArg::Const((prefix.len() + suffix.len()) as i128),
                        ],
                        span,
                    )
                {
                    recv_exp = Some(awt);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Array {
                elem: dst_elem,
                len: dst_len,
            } = self.sema.types.get(exp_ty).clone()
            && matches!(
                &args[0].kind,
                ExprKind::Path { segs, parent_ty_args, ty_args: a_ta }
                    if parent_ty_args.is_empty()
                        && a_ta.is_empty()
                        && matches!(segs.last().map(String::as_str), Some("into" | "from"))
            )
            && match &receiver.kind {
                ExprKind::ArrayRepeat { value, .. } => is_untyped_int_expr(value),
                ExprKind::Array(es) => !es.is_empty() && es.iter().all(is_untyped_int_expr),
                _ => false,
            }
            && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
        {
            let int_cands = [
                TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8, TY_I16, TY_I32, TY_I64,
                TY_I128, TY_ISIZE,
            ];
            let mut uniq: Option<TypeId> = None;
            let mut ambig = false;
            for &ic in &int_cands {
                if self
                    .sema
                    .find_trait_impl_method_with_trait_args(dst_elem, "from", Some(from_tid), &[ic])
                    .is_some()
                {
                    if uniq.is_some() {
                        ambig = true;
                        break;
                    }
                    uniq = Some(ic);
                }
            }
            if !ambig && let Some(src_elem) = uniq {
                recv_exp = Some(self.sema.types.intern_array(src_elem, dst_len));
            }
        }
        if recv_exp.is_none()
            && let ExprKind::MethodCall {
                receiver: inner_recv,
                method: inner_m,
                ty_args: inner_ta,
                args: inner_args,
            } = &receiver.kind
            && matches!(inner_m.as_str(), "as_ref" | "as_mut")
            && inner_ta.is_empty()
            && inner_args.is_empty()
            && let Some(raw_x_ty) = self.quick_infer_expr_ty(inner_recv)
        {
            let is_mut = inner_m == "as_mut";
            let tr_name = if is_mut { "AsMut" } else { "AsRef" };
            if let Some(as_tid) = self.sema.core_trait_id("convert", tr_name) {
                let mut x_cands = vec![raw_x_ty];
                let mut cur = raw_x_ty;
                while let Some(inner) = self.sema.types.deref_inner(cur) {
                    x_cands.push(inner);
                    cur = inner;
                }
                let imp_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&as_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut matched_target: Option<TypeId> = None;
                let mut multi = false;
                for x_ty in x_cands {
                    for &idx in &imp_idxs {
                        let (imp_mod, imp_gens, imp_target, imp_targs, imp_resolved) = {
                            let imp = &self.sema.trait_impls[idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map_or_else(Vec::new, |(_, a)| a.clone()),
                                imp.resolved_target,
                            )
                        };
                        if let Some(rt) = imp_resolved
                            && rt != x_ty
                        {
                            continue;
                        }
                        let subst_opt = if imp_resolved == Some(x_ty) {
                            Some(SubstEnv::default())
                        } else {
                            self.sema
                                .match_impl_target(&imp_gens, &imp_target, x_ty, imp_mod)
                        };
                        let Some(subst) = subst_opt else {
                            continue;
                        };
                        if let Some(GenericArg::Type(t_te)) = imp_targs.first() {
                            self.sema.push_subst(subst);
                            let t_res = self.sema.resolve_type(t_te, imp_mod, Some(x_ty)).ok();
                            self.sema.pop_subst();
                            if let Some(target_t) = t_res {
                                let ref_t = self.sema.types.intern_ref(is_mut, target_t);
                                let has_method = self
                                    .sema
                                    .get_inherent_method(target_t, method)
                                    .is_some()
                                    || self.sema.get_inherent_method(ref_t, method).is_some()
                                    || self
                                        .sema
                                        .find_generic_impl_method(target_t, method)
                                        .is_some()
                                    || self.sema.find_generic_impl_method(ref_t, method).is_some()
                                    || self
                                        .sema
                                        .find_trait_impl_method_ex(
                                            target_t,
                                            method,
                                            None,
                                            &[],
                                            true,
                                        )
                                        .is_some_and(|(ii, ..)| {
                                            self.sema.trait_impls[ii].trait_id.is_some_and(|tid| {
                                                self.sema.traits[tid.0 as usize].mod_id
                                                    == self.mod_id
                                                    || self.sema.modules[self.mod_id]
                                                        .traits
                                                        .values()
                                                        .any(|&t| t == tid)
                                            })
                                        });
                                if has_method {
                                    if matched_target.is_some_and(|prev| prev != ref_t) {
                                        multi = true;
                                        break;
                                    }
                                    matched_target = Some(ref_t);
                                }
                            }
                        }
                    }
                    if multi || matched_target.is_some() {
                        break;
                    }
                }
                if !multi && let Some(ref_t) = matched_target {
                    recv_exp = Some(ref_t);
                }
            }
        }
        if recv_exp.is_none()
            && method == "try_into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
        {
            let target_ty = match self.sema.types.get(exp_ty).clone() {
                TypeKind::Enum(et) => et
                    .variants
                    .iter()
                    .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty),
                _ => None,
            };
            if let Some(tt) = target_ty {
                if let ExprKind::Index { index, .. } = &receiver.kind
                    && matches!(index.kind, ExprKind::Range { .. })
                    && let TypeKind::Ref { mutable, inner } = self.sema.types.get(tt).clone()
                    && let TypeKind::Array { elem, .. } = self.sema.types.get(inner).clone()
                {
                    let sl = self.sema.types.intern_slice(elem);
                    recv_exp = Some(self.sema.types.intern_ref(mutable, sl));
                } else if let TypeKind::Array { elem, .. } = self.sema.types.get(tt).clone()
                    && matches!(
                        &receiver.kind,
                        ExprKind::MethodCall { method: rm, args: rargs, .. }
                            if rm == "collect" && rargs.is_empty()
                    )
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        span,
                    )
                {
                    recv_exp = Some(vt);
                } else if super::ast_util::is_untyped_int_expr(receiver)
                    && !self.sema.types.is_int(tt)
                    && let Some(tf_tid) = self.sema.core_trait_id("convert", "TryFrom")
                {
                    let mut uniq_int: Option<TypeId> = None;
                    let mut multi = false;
                    for int_ty in [
                        TY_I8, TY_I16, TY_I32, TY_I64, TY_I128, TY_ISIZE, TY_U8, TY_U16, TY_U32,
                        TY_U64, TY_U128, TY_USIZE,
                    ] {
                        if self
                            .sema
                            .type_implements_trait_with_args(tt, tf_tid, &[int_ty])
                        {
                            if uniq_int.is_some() {
                                multi = true;
                                break;
                            }
                            uniq_int = Some(int_ty);
                        }
                    }
                    if !multi && let Some(int_ty) = uniq_int {
                        recv_exp = Some(int_ty);
                    }
                }
            }
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(ok_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &receiver.kind
            && cargs.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: cta,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && cta.is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && let Some(err_ty) = self.quick_infer_expr_ty(&cargs[0])
            && let Some(res_gid) = self.sema.core_result_gid()
            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                res_gid,
                vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(err_ty)],
                span,
            )
        {
            recv_exp = Some(rt);
        }
        if recv_exp.is_none()
            && method == "map_err"
            && args.len() == 1
            && matches!(
                &receiver.kind,
                ExprKind::Match { .. } | ExprKind::If { .. } | ExprKind::IfLet { .. }
            )
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(err_v) = et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: ename,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
        {
            // When `map_err(|e| e.with_span(...).at(...))` preserves the exact error
            // type `E`, forward `expected` (`Result<T, E>`) directly to a `match`/`if`
            // receiver (e.g. `darling`'s `match *__item { ... }.map_err(|e| e.with_span(...))`).
            let mut root = cbody.as_ref();
            while let ExprKind::MethodCall { receiver: r, .. } = &root.kind {
                root = r.as_ref();
            }
            if super::ast_util::is_var_path(root, ename) {
                let err_ty = err_v.fields[0].ty;
                let mark = self.hint_env.len();
                self.hint_env.push((ename.clone(), Some(err_ty)));
                let body_ty = self.quick_infer_expr_ty(cbody);
                self.hint_env.truncate(mark);
                if body_ty == Some(err_ty) {
                    recv_exp = Some(exp_ty);
                }
            }
        }
        if recv_exp.is_none()
            && method == "map_err"
            && !matches!(
                &receiver.kind,
                ExprKind::Match { .. }
                    | ExprKind::If { .. }
                    | ExprKind::IfLet { .. }
                    | ExprKind::Loop { .. }
            )
            && !matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, .. }
                    if matches!(rm.as_str(), "or_else" | "map_err" | "ok_or" | "ok_or_else" | "ok_or_raise")
            )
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
                                | "find_map"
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
                                    && !(segs.last().map(String::as_str) == Some("from")
                                        && segs[segs.len() - 2].as_str() == "Result")
                        ) && expr_needs_inference_hint(receiver)
                ))
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let inferred_err_from_arg = if args.len() == 1 {
                let exp_err_ty = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty);
                match &args[0].kind {
                    ExprKind::Path { segs, .. } => self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                            TypeKind::Enum(et)
                                if et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1) =>
                            {
                                Some(et.variants[vidx].fields[0].ty)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            let err_ty = exp_err_ty?;
                            let (egid, vidx) = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                            if self
                                .sema
                                .mono_type_origin
                                .get(&err_ty)
                                .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(egid))
                                && let TypeKind::Enum(err_et) = self.sema.types.get(err_ty)
                                && err_et
                                    .variants
                                    .get(vidx)
                                    .is_some_and(|v| v.fields.len() == 1)
                            {
                                Some(err_et.variants[vidx].fields[0].ty)
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            self.sema
                                .resolve_type_path(segs, self.mod_id, self.self_ty)
                                .and_then(|sty| match self.sema.types.get(sty) {
                                    TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                                        Some(st.fields[0].ty)
                                    }
                                    _ => None,
                                })
                        })
                        .or_else(|| {
                            self.sema
                                .resolve_fn_path(segs, self.mod_id, self.self_ty)
                                .and_then(|fid| {
                                    let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                    (ps.len() == 1).then(|| ps[0])
                                })
                        }),
                    ExprKind::Closure { params, body, .. } if params.len() == 1 => {
                        let p0 = &params[0];
                        p0.ty
                            .as_ref()
                            .filter(|te| !super::ast_util::type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| match &p0.pat.kind {
                                PatKind::Path(segs)
                                | PatKind::Struct { path: segs, .. }
                                | PatKind::TupleStruct { path: segs, .. } => self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    }),
                                _ => None,
                            })
                            .or_else(|| {
                                let out_err = exp_err_ty?;
                                let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &p0.pat.kind
                                else {
                                    return None;
                                };
                                let mut tail = body.as_ref();
                                while let ExprKind::Block { block, .. } = &tail.kind {
                                    if let Some(t) = block.tail.as_deref() {
                                        tail = t;
                                    } else {
                                        break;
                                    }
                                }
                                if super::is_var_path(tail, pname) {
                                    return Some(out_err);
                                }
                                if let Some(scanned_err) = self.scan_expr_for_var_hint(pname, body)
                                    && !self.sema.types.is_unsized(scanned_err)
                                {
                                    return Some(scanned_err);
                                }
                                if let ExprKind::MethodCall {
                                    receiver: mrecv,
                                    method: mm,
                                    args: margs,
                                    ..
                                } = &tail.kind
                                    && let Some(arg_pos) =
                                        margs.iter().position(|a| super::is_var_path(a, pname))
                                    && let Some(rty) = self.quick_infer_expr_ty(mrecv)
                                {
                                    let rbase = self.sema.types.deref_inner(rty).unwrap_or(rty);
                                    let is_id_method = self
                                        .sema
                                        .find_generic_impl_method(rbase, mm)
                                        .is_some_and(|(_, _, fd, ..)| {
                                            let param_idx = arg_pos
                                                + usize::from(matches!(
                                                    fd.params.first(),
                                                    Some(FnParam::SelfParam { .. })
                                                ));
                                            matches!(
                                                (fd.params.get(param_idx), &fd.ret),
                                                (
                                                    Some(FnParam::Typed {
                                                        ty: TypeExpr {
                                                            kind: TypeExprKind::Path { segs: ps, args: pa },
                                                            ..
                                                        },
                                                        ..
                                                    }),
                                                    Some(TypeExpr {
                                                        kind: TypeExprKind::Path { segs: rs, args: ra },
                                                        ..
                                                    }),
                                                ) if ps.len() == 1
                                                    && pa.is_empty()
                                                    && rs.len() == 1
                                                    && ra.is_empty()
                                                    && rs[0] == ps[0]
                                                    && fd.generics.iter().any(|gp| matches!(
                                                        gp,
                                                        GenericParam::Type { name, .. } if name == &ps[0]
                                                    ))
                                            )
                                        });
                                    if is_id_method {
                                        return Some(out_err);
                                    }
                                }
                                None
                            })
                    }
                    _ => None,
                }
            } else {
                None
            };
            if let Some(err_hint) = inferred_err_from_arg
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(err_hint)],
                    span,
                )
            {
                recv_exp = Some(rt);
            }
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let ExprKind::Array(es) = &receiver.kind
            && !es.is_empty()
            && es.iter().all(is_untyped_int_expr)
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && params.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &params[0].pat.kind
            && let Some(elem_ty) = self.scan_expr_for_var_hint(pname, body)
            && self.sema.types.is_int(elem_ty)
        {
            recv_exp = Some(self.sema.types.intern_array(elem_ty, es.len() as u64));
        }
        // Propagate `expected` through builder / iterator-adaptor chains rooted at a free fn or
        // method call: (a) `self -> Self` (`elaborate(...).filter_only_self()`), and
        // (b) `self -> Wrapper<..., Self>` (`...filter_to_traits()` -> `FilterToTraits<I, Self>`).
        if recv_exp.is_none()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(
                receiver.kind,
                ExprKind::Call { .. } | ExprKind::MethodCall { .. }
            )
            && !self.sema.types.is_unsized(exp_ty)
        {
            if self
                .sema
                .find_generic_impl_method(exp_ty, method)
                .is_some_and(|(_, _, fdecl, _, _, _)| {
                    fdecl.ret.as_ref().is_some_and(|rt| {
                        matches!(&rt.kind, TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"])
                    })
                })
            {
                recv_exp = Some(exp_ty);
            } else if let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned() {
                let eff_egid = self.unwrap_generic_type_alias(egid);
                for (mi, ma) in emargs.iter().enumerate() {
                    if let MonoArg::Type(cand_ty) = *ma
                        && !self.sema.types.is_unsized(cand_ty)
                        && let Some((_, _, fdecl, _, fn_mod, _)) =
                            self.sema.find_generic_impl_method(cand_ty, method)
                        && let Some(TypeExpr {
                            kind: TypeExprKind::Path { segs: rsegs, args: rargs },
                            ..
                        }) = &fdecl.ret
                        && self
                            .sema
                            .resolve_generic_type_path(rsegs, fn_mod)
                            .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_egid)
                        && matches!(
                            rargs.get(mi),
                            Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            })) if segs.as_slice() == ["Self"] && args.is_empty()
                        )
                    {
                        recv_exp = Some(cand_ty);
                        break;
                    }
                }
            }
        }
        // Builder chain rooted at a generic type constructor `Type::ctor(...).m1(...).m2(...)`:
        // 1) If `expected` is a concrete instantiation of `Type` and `method` returns `Self`,
        //    propagate `expected` down the builder chain.
        // 2) If `expected` is `None` and `method` is uniquely implemented on a concrete
        //    specialized impl of `Type` (e.g. `impl<'a> Snippet<'a, Patch<'a>> { fn patches(...) }`),
        //    propagate that unique concrete instantiation down the chain.
        if recv_exp.is_none()
            && let Some(chain_gid) = {
                let mut cur = receiver;
                for _ in 0..16 {
                    match &cur.kind {
                        ExprKind::MethodCall { receiver: r, .. } => cur = r,
                        _ => break,
                    }
                }
                if let ExprKind::Call { callee, .. } = &cur.kind
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args: ctor_ty_args,
                    } = &callee.kind
                    && segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && ctor_ty_args.is_empty()
                {
                    self.sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                } else {
                    None
                }
            }
        {
            if let Some(exp_ty) = expected
                && self
                    .sema
                    .mono_type_origin
                    .get(&exp_ty)
                    .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == chain_gid)
                && self
                    .sema
                    .find_generic_impl_method(exp_ty, method)
                    .is_some_and(|(_, _, fdecl, _, _, _)| {
                        fdecl.ret.as_ref().is_some_and(|rt| {
                            matches!(&rt.kind, TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"])
                        })
                    })
            {
                recv_exp = Some(exp_ty);
            } else if expected.is_none()
                && !self.sema.generic_impls.iter().any(|imp| {
                    !imp.block.generics.is_empty()
                        && imp
                            .block
                            .items
                            .iter()
                            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method))
                        && matches!(
                            &imp.block.target.kind,
                            TypeExprKind::Path { segs, .. }
                                if self
                                    .sema
                                    .resolve_generic_type_path(segs, imp.mod_id)
                                    .is_some_and(|g| self.unwrap_generic_type_alias(g) == chain_gid)
                        )
                })
            {
                let mut unique_ty: Option<TypeId> = None;
                let mut ambiguous = false;
                for ((ty, mname), _) in &self.sema.inherent_methods {
                    if mname == method
                        && self
                            .sema
                            .mono_type_origin
                            .get(ty)
                            .is_some_and(|(og, _)| self.unwrap_generic_type_alias(*og) == chain_gid)
                    {
                        if let Some(prev) = unique_ty {
                            if prev != *ty {
                                ambiguous = true;
                                break;
                            }
                        } else {
                            unique_ty = Some(*ty);
                        }
                    }
                }
                if !ambiguous && unique_ty.is_none() {
                    let n_imp = self.sema.generic_impls.len();
                    for idx in 0..n_imp {
                        let imp = &self.sema.generic_impls[idx];
                        if !imp.block.generics.is_empty() {
                            continue;
                        }
                        let has_m = imp
                            .block
                            .items
                            .iter()
                            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method));
                        if !has_m {
                            continue;
                        }
                        let imp_mod = imp.mod_id;
                        let imp_target = imp.block.target.clone();
                        let matches_gid = match &imp_target.kind {
                            TypeExprKind::Path { segs: tsegs, .. } => self
                                .sema
                                .resolve_generic_type_path(tsegs, imp_mod)
                                .is_some_and(|g| self.unwrap_generic_type_alias(g) == chain_gid),
                            _ => false,
                        };
                        if matches_gid
                            && let Ok(ct) = self.sema.resolve_type(&imp_target, imp_mod, None)
                        {
                            if let Some(prev) = unique_ty {
                                if prev != ct {
                                    ambiguous = true;
                                    break;
                                }
                            } else {
                                unique_ty = Some(ct);
                            }
                        }
                    }
                }
                if !ambiguous && let Some(ct) = unique_ty {
                    recv_exp = Some(ct);
                }
            }
        }
        if recv_exp.is_none()
            && let Some(exp_ty) = expected
            && let Some(recv_gid) = {
                let mut inner_r = receiver;
                let mut unwrapped_res_or_opt = false;
                loop {
                    match &inner_r.kind {
                        ExprKind::Try(e) => {
                            inner_r = e.as_ref();
                            unwrapped_res_or_opt = true;
                        }
                        ExprKind::MethodCall {
                            receiver: r,
                            method: m,
                            ..
                        } if matches!(m.as_str(), "unwrap" | "expect") => {
                            inner_r = r.as_ref();
                            unwrapped_res_or_opt = true;
                        }
                        _ => break,
                    }
                }
                if let ExprKind::Call { callee, .. } = &inner_r.kind
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args: ctor_ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ctor_ty_args.is_empty()
                {
                    if !unwrapped_res_or_opt && segs.len() >= 2 {
                        self.sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                    } else {
                        None
                    }
                    .or_else(|| {
                        let gfid = self.sema.resolve_generic_fn_path(segs, self.mod_id)?;
                        let tpl = &self.sema.generic_fns[gfid.0 as usize];
                        let ret_te = tpl.decl.ret.as_ref()?;
                        let inner_te = if unwrapped_res_or_opt {
                            match &ret_te.kind {
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                } if matches!(
                                    rsegs.last().map(String::as_str),
                                    Some("Result" | "Option")
                                ) && let Some(GenericArg::Type(ok_te)) = rargs.first() =>
                                {
                                    ok_te
                                }
                                _ => return None,
                            }
                        } else {
                            ret_te
                        };
                        match &inner_te.kind {
                            TypeExprKind::Path { segs: isegs, .. } => self
                                .sema
                                .resolve_generic_type_path(isegs, tpl.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g)),
                            _ => None,
                        }
                    })
                } else {
                    None
                }
            }
        {
            // Infer receiver type for builder/wrapper chains like `RcVecBuilder::new().build()`
            // or `rand::generate(rng)?.expose()` by unifying `method`'s return type on
            // `impl<...> Recv<...>` against `expected`.
            let n_imp = self.sema.generic_impls.len();
            for idx in 0..n_imp {
                let imp_mod = self.sema.generic_impls[idx].mod_id;
                let imp_target = self.sema.generic_impls[idx].block.target.clone();
                let target_matches = match &imp_target.kind {
                    TypeExprKind::Path { segs: tsegs, .. } => self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .is_some_and(|g| self.unwrap_generic_type_alias(g) == recv_gid),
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
        let try_err = if method == "map_err" {
            self.try_err_hint
        } else {
            None
        };
        let try_ok = if self.nom_parser_ie.is_some() && method == "context" {
            self.try_ok_hint
        } else {
            self.try_ok_hint.take().or_else(|| {
                if matches!(
                    method,
                    "map_err"
                        | "or_else"
                        | "read_error"
                        | "context"
                        | "with_context"
                        | "or_raise"
                        | "or_error"
                ) && let Some(exp_ty) = expected
                    && let TypeKind::Enum(et) = self.sema.types.get(exp_ty)
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    Some(ok_v.fields[0].ty)
                } else {
                    None
                }
            })
        };
        if recv_exp.is_none()
            && method == "map_err"
            && args.len() == 1
            && (self.expr_has_unbound_generic_ret(receiver)
                || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. } if matches!(callee.kind, ExprKind::Call { .. })
                ))
            && let Some(out_err) = expected
                .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                })
                .or(try_err)
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && {
                let mut tail = body.as_ref();
                while let ExprKind::Block { block, .. } = &tail.kind {
                    if let Some(t) = block.tail.as_deref() {
                        tail = t;
                    } else {
                        break;
                    }
                }
                let is_map_src = matches!(
                    &tail.kind,
                    ExprKind::MethodCall { method: cm, .. } if cm == "map_src"
                );
                let is_endomorphic_err_chain = if !is_map_src
                    && params.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &params[0].pat.kind
                {
                    let mut cur = tail;
                    let mut methods_on_e: Vec<&str> = Vec::new();
                    for _ in 0..8 {
                        if let ExprKind::MethodCall {
                            receiver: mr,
                            method: mm,
                            ..
                        } = &cur.kind
                        {
                            methods_on_e.push(mm.as_str());
                            cur = mr.as_ref();
                        } else {
                            break;
                        }
                    }
                    !methods_on_e.is_empty()
                        && super::is_var_path(cur, pname)
                        && methods_on_e.iter().all(|m| {
                            self.sema
                                .get_inherent_method(out_err, m)
                                .is_some_and(|fid| self.sema.fn_sigs[fid.0 as usize].ret == out_err)
                                || self.sema.find_generic_impl_method(out_err, m).is_some_and(
                                    |(_, _, fdecl, _, fn_mod, _)| {
                                        fdecl.ret.as_ref().is_some_and(|rt| {
                                            matches!(&rt.kind, TypeExprKind::Path { segs, .. } if segs.as_slice() == ["Self"])
                                                || self
                                                    .sema
                                                    .resolve_type(rt, fn_mod, Some(out_err))
                                                    .ok()
                                                    == Some(out_err)
                                        })
                                    },
                                )
                        })
                } else {
                    false
                };
                let is_generic_pass_through = if !is_map_src
                    && !is_endomorphic_err_chain
                    && params.len() == 1
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &params[0].pat.kind
                    && let ExprKind::MethodCall {
                        receiver: mrecv,
                        method: mm,
                        args: margs,
                        ..
                    } = &tail.kind
                    && let Some(arg_pos) = margs.iter().position(|a| super::is_var_path(a, pname))
                    && let Some(rty) = self.quick_infer_expr_ty(mrecv)
                {
                    let rbase = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let is_identity_generic_method = |fd: &FnDecl| {
                        let param_idx = arg_pos
                            + usize::from(matches!(
                                fd.params.first(),
                                Some(FnParam::SelfParam { .. })
                            ));
                        matches!(
                            (
                                fd.params.get(param_idx),
                                &fd.ret,
                            ),
                            (
                                Some(FnParam::Typed {
                                    ty: TypeExpr {
                                        kind: TypeExprKind::Path { segs: ps, args: pa },
                                        ..
                                    },
                                    ..
                                }),
                                Some(TypeExpr {
                                    kind: TypeExprKind::Path { segs: rs, args: ra },
                                    ..
                                }),
                            ) if ps.len() == 1
                                && pa.is_empty()
                                && rs.len() == 1
                                && ra.is_empty()
                                && rs[0] == ps[0]
                                && fd.generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &ps[0])
                                })
                        )
                    };
                    self.sema
                        .find_generic_impl_method(rbase, mm)
                        .is_some_and(|(_, _, fd, ..)| is_identity_generic_method(&fd))
                } else {
                    false
                };
                is_map_src || is_endomorphic_err_chain || is_generic_pass_through
            }
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            recv_exp = self
                .sema
                .instantiate_generic_type_mono(
                    res_gid,
                    vec![
                        MonoArg::Type(try_ok.unwrap_or(TY_UNIT)),
                        MonoArg::Type(out_err),
                    ],
                    span,
                )
                .ok();
        }
        if recv_exp.is_none()
            && method == "map_err"
            && args.len() == 1
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "map_err"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        )
            )
            && let Some(err_t) = match &args[0].kind {
                ExprKind::Path { segs, .. } => self
                    .sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                        TypeKind::Enum(et)
                            if et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1) =>
                        {
                            Some(et.variants[vidx].fields[0].ty)
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .and_then(|sty| match self.sema.types.get(sty) {
                                TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                                    Some(st.fields[0].ty)
                                }
                                _ => None,
                            })
                    })
                    .or_else(|| {
                        self.sema
                            .resolve_fn_path(segs, self.mod_id, self.self_ty)
                            .and_then(|fid| {
                                let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                (ps.len() == 1).then(|| ps[0])
                            })
                    }),
                _ => None,
            }
        {
            self.try_err_hint = Some(err_t);
            if let Some(ok_ty) = try_ok
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_t)],
                        span,
                    )
                    .ok();
            }
        }
        if recv_exp.is_none()
            && let Some(ok_ty) = try_ok
        {
            if method == "transpose"
                && args.is_empty()
                && let TypeKind::Enum(et) = self.sema.types.get(ok_ty).clone()
                && let Some(sv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
            {
                self.try_ok_hint = Some(sv.fields[0].ty);
            } else if method == "optional"
                && args.is_empty()
                && let TypeKind::Enum(et) = self.sema.types.get(ok_ty).clone()
                && let Some(sv) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(sv.fields[0].ty), MonoArg::Type(TY_UNIT)],
                        span,
                    )
                    .ok();
            } else if method == "map_err"
                && args.len() == 1
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Some(err_t) = match &args[0].kind {
                    ExprKind::Path { segs, .. } => self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                            TypeKind::Enum(et)
                                if et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1) =>
                            {
                                Some(et.variants[vidx].fields[0].ty)
                            }
                            _ => None,
                        })
                        .or_else(|| {
                            self.sema
                                .resolve_type_path(segs, self.mod_id, self.self_ty)
                                .and_then(|sty| match self.sema.types.get(sty) {
                                    TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1 => {
                                        Some(st.fields[0].ty)
                                    }
                                    _ => None,
                                })
                        })
                        .or_else(|| {
                            self.sema
                                .resolve_fn_path(segs, self.mod_id, self.self_ty)
                                .and_then(|fid| {
                                    let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                    (ps.len() == 1).then(|| ps[0])
                                })
                        }),
                    _ => None,
                }
                && matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: rm, args: rargs, .. }
                        if rm == "map_err"
                            && rargs.len() == 1
                            && matches!(
                                &rargs[0].kind,
                                ExprKind::Path { segs, .. }
                                    if matches!(segs.last().map(String::as_str), Some("into" | "from"))
                            )
                )
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_t)],
                        span,
                    )
                    .ok();
            } else if (method == "ok" && args.is_empty())
                || (matches!(
                    method,
                    "map_err"
                        | "or_else"
                        | "read_error"
                        | "context"
                        | "with_context"
                        | "or_raise"
                        | "or_error"
                ) && (matches!(
                    &receiver.kind,
                    ExprKind::MethodCall { method: rm, .. }
                        if matches!(
                            rm.as_str(),
                            "map_err"
                                | "or_else"
                                | "map"
                                | "and_then"
                                | "find_map"
                                | "filter"
                                | "get"
                                | "get_mut"
                                | "collect"
                                | "try_collect"
                                | "ok_or"
                                | "ok_or_else"
                                | "ok_or_raise"
                                | "transpose"
                                | "try_into"
                                | "parse"
                                | "map_or"
                                | "map_or_else"
                        )
                ) || matches!(
                    &receiver.kind,
                    ExprKind::Field { field: FieldName::Named(fnm), .. } if fnm == "await"
                ) || matches!(
                    &receiver.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. }
                                if segs.last().is_some_and(|s| matches!(s.as_str(), "try_into" | "try_from"))
                        )
                ) || matches!(
                    &receiver.kind,
                    ExprKind::If { .. } | ExprKind::IfLet { .. } | ExprKind::Match { .. }
                )))
            {
                self.try_ok_hint = Some(ok_ty);
            } else if matches!(
                method,
                "map_err"
                    | "or_else"
                    | "read_error"
                    | "context"
                    | "with_context"
                    | "or_raise"
                    | "or_error"
            ) && !matches!(
                receiver.kind,
                ExprKind::Match { .. }
                    | ExprKind::If { .. }
                    | ExprKind::IfLet { .. }
                    | ExprKind::Loop { .. }
                    | ExprKind::Try(_)
            ) && (expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver))
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                let err_t_opt = if method == "map_err" && args.len() == 1 {
                    match &args[0].kind {
                        ExprKind::Path { segs, .. } => self
                            .sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et)
                                    if et
                                        .variants
                                        .get(vidx)
                                        .is_some_and(|v| v.fields.len() == 1) =>
                                {
                                    Some(et.variants[vidx].fields[0].ty)
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_type_path(segs, self.mod_id, self.self_ty)
                                    .and_then(|sty| match self.sema.types.get(sty) {
                                        TypeKind::Struct(st)
                                            if st.is_tuple && st.fields.len() == 1 =>
                                        {
                                            Some(st.fields[0].ty)
                                        }
                                        _ => None,
                                    })
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_fn_path(segs, self.mod_id, self.self_ty)
                                    .and_then(|fid| {
                                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                        (ps.len() == 1).then(|| ps[0])
                                    })
                            }),
                        ExprKind::Closure { params, .. } if params.len() == 1 => {
                            let p0 = &params[0];
                            p0.ty
                                .as_ref()
                                .filter(|te| !super::ast_util::type_expr_has_infer(te))
                                .and_then(|te| {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                })
                                .or_else(|| match &p0.pat.kind {
                                    PatKind::Path(segs)
                                    | PatKind::Struct { path: segs, .. }
                                    | PatKind::TupleStruct { path: segs, .. } => self
                                        .sema
                                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                        .map(|(ety, _)| ety)
                                        .or_else(|| {
                                            self.sema.resolve_type_path(
                                                segs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        }),
                                    _ => None,
                                })
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(err_t) = err_t_opt {
                    recv_exp = self
                        .sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_t)],
                            span,
                        )
                        .ok();
                } else {
                    self.try_ok_hint = Some(ok_ty);
                }
            } else if matches!(method, "ok_or" | "ok_or_else" | "ok_or_raise")
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                recv_exp = self
                    .sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(ok_ty)], span)
                    .ok();
            }
        }
        if recv_exp.is_none()
            && self.try_ok_hint.is_none()
            && (args.is_empty() || (method == "expect" && args.len() == 1))
            && let Some(exp_ty) = expected
            && exp_ty != TY_BOOL
            && !self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(og, _)| {
                    Some(*og) == self.sema.core_result_gid()
                        || Some(*og) == self.sema.core_option_gid()
                })
            && (matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, ty_args: rta, args: ra, .. }
                    if rta.is_empty()
                        && ra.is_empty()
                        && matches!(
                            rm.as_str(),
                            "try_into"
                                | "parse"
                                | "last_chunk"
                                | "first_chunk"
                                | "last_chunk_mut"
                                | "first_chunk_mut"
                                | "split_first_chunk"
                                | "split_first_chunk_mut"
                                | "split_last_chunk"
                                | "split_last_chunk_mut"
                        )
            ) || matches!(
                &receiver.kind,
                ExprKind::Call { callee, .. }
                    if matches!(
                        &callee.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args: cta }
                            if parent_ty_args.is_empty()
                                && cta.is_empty()
                                && segs.last().is_some_and(|s| matches!(s.as_str(), "try_into" | "try_from"))
                    )
            ))
        {
            self.try_ok_hint = Some(exp_ty);
        }
        if recv_exp.is_none()
            && self.try_ok_hint.is_none()
            && ((method == "map" && args.len() == 1) || (method == "map_or" && args.len() == 2))
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: ata,
            } = &args[usize::from(method == "map_or")].kind
            && parent_ty_args.is_empty()
            && ata.is_empty()
            && let Some((ety, vidx)) =
                self.sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
            && let TypeKind::Enum(et) = self.sema.types.get(ety)
            && et.variants.get(vidx).is_some_and(|v| v.fields.len() == 1)
        {
            self.try_ok_hint = Some(et.variants[vidx].fields[0].ty);
        }
        if recv_exp.is_none()
            && expected.is_none()
            && matches!(method, "unwrap_or_else" | "or_else")
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.is_empty()
            && let Some(bty) = self.quick_infer_expr_ty(cbody)
            && bty != TY_UNIT
            && bty != TY_NEVER
            && !self.sema.types.is_unsized(bty)
        {
            if method == "or_else" {
                recv_exp = Some(bty);
            } else if self.try_ok_hint.is_none() {
                self.try_ok_hint = Some(bty);
            }
        }
        if method == "and_then"
            && self.try_err_hint.is_none()
            && args.len() == 1
            && matches!(
                &receiver.kind,
                ExprKind::MethodCall { method: rm, args: rargs, .. }
                    if rm == "map_err"
                        && rargs.len() == 1
                        && matches!(
                            &rargs[0].kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("into" | "from"))
                        )
            )
            && !self.is_inferring_ret
        {
            let err_from_ret = match self.sema.types.get(self.ret_ty) {
                TypeKind::Enum(et) => et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
                    .or_else(|| {
                        let some_ty = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)?
                            .fields[0]
                            .ty;
                        if let TypeKind::Enum(inner_et) = self.sema.types.get(some_ty) {
                            inner_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    }),
                _ => None,
            };
            if let Some(et) = err_from_ret {
                self.try_err_hint = Some(et);
            }
        }
        if recv_exp.is_none()
            && method == "get"
            && args.len() == 1
            && let Some(arg_ty) = self.quick_infer_expr_ty(&args[0])
        {
            let mut inner = receiver;
            let mut peeled_try = false;
            loop {
                match &inner.kind {
                    ExprKind::Try(e) => {
                        peeled_try = true;
                        inner = e;
                    }
                    ExprKind::MethodCall {
                        receiver: r2,
                        method: m2,
                        ..
                    } if matches!(
                        m2.as_str(),
                        "read_error" | "context" | "with_context" | "map_err"
                    ) =>
                    {
                        inner = r2;
                    }
                    _ => break,
                }
            }
            if let ExprKind::MethodCall {
                method: inner_m,
                ty_args: rta,
                ..
            } = &inner.kind
                && rta.len() == 1
                && let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pa },
                    ..
                }) = &rta[0]
                && pa.len() == 1
                && matches!(&pa[0], GenericArg::Type(te) if super::ast_util::type_expr_has_infer(te))
                && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                && let eff_gid = self.unwrap_generic_type_alias(gid)
                && self.sema.generic_types[eff_gid.0 as usize].generics.len() == 1
                && let Ok(inst_ty) =
                    self.sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(arg_ty)], span)
                && self.sema.find_generic_impl_method(inst_ty, "get").is_some()
            {
                let hinted_ty = if peeled_try && matches!(inner_m.as_str(), "read_at" | "read") {
                    self.sema.types.intern_ref(false, inst_ty)
                } else {
                    inst_ty
                };
                recv_exp = Some(hinted_ty);
            }
        }
        // Propagate generic impl associated-type constraints (e.g. `Ptr::as_ref` / `as_mut`
        // requiring `I: Invariants<Alignment = Aligned, Validity = Valid>`) back into an
        // unbound generic receiver method like `ptr.recall_validity().as_ref()`.
        if recv_exp.is_none()
            && let ExprKind::MethodCall {
                receiver: inner_recv,
                ..
            } = &receiver.kind
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(inner_ty) = self.quick_infer_expr_ty(inner_recv)
        {
            recv_exp = self.infer_invariants_ptr_hint(inner_ty, method, span);
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && params.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &params[0].pat.kind
            && matches!(
                &body.kind,
                ExprKind::Unary { op: UnaryOp::Deref, expr: de } if super::is_var_path(de, pname)
            )
            && let ExprKind::MethodCall {
                receiver: ok_recv,
                method: ok_m,
                args: ok_args,
                ..
            } = &receiver.kind
            && ok_m == "ok"
            && ok_args.is_empty()
            && matches!(
                &ok_recv.kind,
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
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(box_ty) = self.sema.instantiate_generic_type_mono(
                bgid,
                vec![MonoArg::Type(sv.fields[0].ty)],
                span,
            )
            && let Ok(opt_box) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(box_ty)], span)
        {
            recv_exp = Some(opt_box);
        }
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((ogid, omargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && Some(ogid) == self.sema.core_option_gid()
            && let Some(&MonoArg::Type(out_elem)) = omargs.first()
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && !matches!(
                &cbody.kind,
                ExprKind::MethodCall {
                    receiver: cr,
                    method: cm,
                    ..
                } if super::is_var_path(cr, pname)
                    && matches!(
                        cm.as_str(),
                        "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
                    )
            )
            && self.expr_has_unbound_generic_ret(receiver)
            && let Some(in_elem) = self.unwrap_var_use(cbody, pname, out_elem).or_else(|| {
                let ExprKind::Field {
                    base: fb,
                    field: ffield,
                } = &cbody.kind
                else {
                    return None;
                };
                if !super::is_var_path(fb, pname) {
                    return None;
                }
                let mut cur = receiver;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => cur = inner,
                        ExprKind::MethodCall {
                            receiver: r2,
                            method: m2,
                            ..
                        } if matches!(
                            m2.as_str(),
                            "unwrap" | "expect" | "ok_or" | "ok_or_else" | "ok_or_raise"
                        ) =>
                        {
                            cur = r2;
                        }
                        _ => break,
                    }
                }
                let ExprKind::MethodCall { ty_args: rta, .. } = &cur.kind else {
                    return None;
                };
                if rta.len() != 1 {
                    return None;
                }
                let GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: osegs,
                            args: oargs,
                        },
                    ..
                }) = &rta[0]
                else {
                    return None;
                };
                if oargs.len() != 1
                    || self
                        .sema
                        .resolve_generic_type_path(osegs, self.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        != Some(ogid)
                {
                    return None;
                }
                let GenericArg::Type(TypeExpr {
                    kind:
                        TypeExprKind::Path {
                            segs: isegs,
                            args: iargs,
                        },
                    ..
                }) = &oargs[0]
                else {
                    return None;
                };
                if !iargs
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if super::type_expr_has_infer(t)))
                {
                    return None;
                }
                let raw_igid = self.sema.resolve_generic_type_path(isegs, self.mod_id)?;
                let igid = self.unwrap_generic_type_alias(raw_igid);
                let tpl = self.sema.generic_types[igid.0 as usize].clone();
                let field_te = match (&tpl.kind, ffield) {
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Index(idx),
                    ) => match &sd.kind {
                        StructKind::Tuple(tfs) => tfs.get(*idx as usize).map(|f| f.ty.clone()),
                        _ => None,
                    },
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Named(fnm),
                    ) => match &sd.kind {
                        StructKind::Named(nfs) => {
                            nfs.iter().find(|f| f.name == *fnm).map(|f| f.ty.clone())
                        }
                        _ => None,
                    },
                    _ => None,
                }?;
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    &field_te,
                    out_elem,
                    &tpl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    tpl.mod_id,
                    None,
                );
                let (_, margs) = self
                    .finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        span,
                    )
                    .ok()?;
                self.sema
                    .instantiate_generic_type_mono(igid, margs, span)
                    .ok()
            })
            && !self.sema.types.is_unsized(in_elem)
            && let Ok(in_opt) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(in_elem)], span)
        {
            recv_exp = Some(in_opt);
        }
        // Propagate array length `N` from expected `[U; N]` into `array::from_fn(|i| ...).map(f)`.
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let TypeKind::Array { len: arr_len, .. } = *self.sema.types.get(exp_ty)
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && rargs.len() == 1
            && let ExprKind::Path {
                segs: rsegs,
                parent_ty_args: rpta,
                ty_args: rta,
            } = &rcallee.kind
            && rpta.is_empty()
            && rta.is_empty()
            && rsegs.last().map(String::as_str) == Some("from_fn")
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &rargs[0].kind
            && cparams.len() == 1
        {
            let mark = self.hint_env.len();
            self.push_pat_hint_bindings(&cparams[0].pat, TY_USIZE, "");
            let elem_ty = self
                .quick_infer_expr_ty(cbody)
                .or_else(|| super::ast_util::is_untyped_int_expr(cbody).then_some(TY_USIZE));
            self.hint_env.truncate(mark);
            if let Some(et) = elem_ty
                && !self.sema.types.is_unsized(et)
            {
                recv_exp = Some(self.sema.types.intern_array(et, arr_len));
            }
        }
        // Propagate element type from `.map(FnPath)` (e.g. `repeat_n(2, n).map(AtomicU8::new)`)
        // into `repeat_n` / `repeat` / `once` when arg 0 is an untyped numeric literal.
        if recv_exp.is_none()
            && method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && !rargs.is_empty()
            && (super::ast_util::is_untyped_int_expr(&rargs[0])
                || super::ast_util::is_untyped_float_expr(&rargs[0]))
            && let ExprKind::Path {
                segs: rsegs,
                parent_ty_args: rpta,
                ty_args: rta,
            } = &rcallee.kind
            && rpta.is_empty()
            && rta.is_empty()
            && let Some(iter_struct) = match rsegs.last().map(String::as_str) {
                Some("repeat_n") if rargs.len() == 2 => Some("RepeatN"),
                Some("repeat") if rargs.len() == 1 => Some("Repeat"),
                Some("once") if rargs.len() == 1 => Some("Once"),
                _ => None,
            }
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpta,
                ty_args: fta,
            } = &args[0].kind
            && fpta.is_empty()
            && fta.is_empty()
        {
            let fn_param0: Option<TypeId> = self
                .sema
                .resolve_fn_path(fsegs, self.mod_id, self.self_ty)
                .and_then(|fid| {
                    let sig = &self.sema.fn_sigs[fid.0 as usize];
                    (sig.params.len() == 1).then_some(sig.params[0])
                })
                .or_else(|| {
                    if fsegs.len() >= 2
                        && let Some(owner) = self.sema.resolve_type_path_or_assoc(
                            &fsegs[..fsegs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(fid) =
                            self.sema.get_inherent_method(owner, fsegs.last().unwrap())
                    {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        (sig.params.len() == 1).then_some(sig.params[0])
                    } else {
                        None
                    }
                });
            if let Some(p0) = fn_param0
                && self.sema.types.is_numeric(p0)
                && let Some(igid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from(iter_struct),
                    ],
                    self.mod_id,
                )
                && let Ok(ity) =
                    self.sema
                        .instantiate_generic_type_mono(igid, vec![MonoArg::Type(p0)], span)
            {
                recv_exp = Some(ity);
            }
        }
        if recv_exp.is_none()
            && method == "ok"
            && args.is_empty()
            && self.expr_has_unbound_generic_ret(receiver)
            && !match &receiver.kind {
                ExprKind::MethodCall { args: rargs, .. } | ExprKind::Call { args: rargs, .. } => {
                    rargs
                        .iter()
                        .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                }
                _ => false,
            }
            && let Some(exp_ty) = expected
            && let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
            && let Some(rgid) = self.sema.core_result_gid()
            && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(sv.fields[0].ty), MonoArg::Type(TY_UNIT)],
                span,
            )
        {
            recv_exp = Some(res_ty);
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
            && method == "rev"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "Rev"
            && let [MonoArg::Type(inner_iter)] = emargs.as_slice()
        {
            recv_exp = Some(*inner_iter);
        }
        if recv_exp.is_none()
            && method == "into_iter"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[egid.0 as usize].name == "IntoIter"
            && let Some(MonoArg::Type(arg_ty)) = emargs.first()
            && let ExprKind::MethodCall {
                method: inner_m,
                ty_args: inner_ta,
                args: inner_args,
                ..
            } = &receiver.kind
            && inner_m == "collect"
            && inner_args.is_empty()
            && inner_ta.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs, args: pargs },
                ..
            }) = &inner_ta[0]
            && pargs.len() == 1
            && matches!(pargs[0], GenericArg::Type(ref te) if super::type_expr_has_infer(te))
            && let Some(cgid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && let Ok(cty) =
                self.sema
                    .instantiate_generic_type_mono(cgid, vec![MonoArg::Type(*arg_ty)], span)
        {
            recv_exp = Some(cty);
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
                self.sema.sync_trait_impl_index();
                let fi_impls = self
                    .sema
                    .trait_impls_by_trait
                    .get(&fi_tid)
                    .cloned()
                    .unwrap_or_default();
                for idx in fi_impls {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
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
            && matches!(
                method,
                "map" | "flat_map" | "filter" | "filter_map" | "for_each" | "try_for_each"
            )
            && args.len() == 1
            && let ExprKind::Range {
                start: Some(lo),
                end: Some(hi),
                inclusive,
            } = &receiver.kind
            && super::is_untyped_int_expr(lo)
            && super::is_untyped_int_expr(hi)
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && let PatKind::Ident {
                name: pname,
                subpat: None,
                ..
            } = &cparams[0].pat.kind
            && let Some(raw_et) = self.scan_expr_for_var_hint(pname, cbody)
            && let et = self.sema.types.deref_inner(raw_et).unwrap_or(raw_et)
            && self.sema.types.is_int(et)
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[core_mod].submodules.get("ops")
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(if *inclusive {
                "RangeInclusive"
            } else {
                "Range"
            })
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(et)], span)
        {
            recv_exp = Some(rty);
        }
        if recv_exp.is_none()
            && matches!(method, "reborrow_shared" | "reborrow")
            && args.is_empty()
            && let Some(exp_ty) = expected
            && matches!(receiver.kind, ExprKind::MethodCall { .. })
            && let Some((pgid, pmargs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && self.sema.generic_types[pgid.0 as usize].name == "Ptr"
            && pmargs.len() == 2
            && let MonoArg::Type(pt_ty) = pmargs[0]
            && let Ok(ptr_hint) = self.sema.instantiate_generic_type_mono(
                pgid,
                vec![MonoArg::Type(pt_ty), pmargs[1].clone()],
                span,
            )
        {
            recv_exp = Some(ptr_hint);
        }
        if recv_exp.is_none()
            && method == "read"
            && args.is_empty()
            && let ExprKind::MethodCall {
                method: rm,
                ty_args: rta,
                args: rargs,
                ..
            } = &receiver.kind
            && rm == "recall_validity"
            && rargs.is_empty()
            && matches!(
                rta.first(),
                Some(GenericArg::Type(te)) if super::ast_util::type_expr_has_infer(te)
            )
        {
            self.sema.sync_generic_impl_index();
            if let Some(cands) = self.sema.generic_impl_method_index.get("read").cloned() {
                for (gi, _) in cands {
                    let imp = self.sema.generic_impls[gi].clone();
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                        continue;
                    };
                    if tsegs.last().map(String::as_str) != Some("Ptr") {
                        continue;
                    }
                    let Some(pgid) = self
                        .sema
                        .resolve_generic_type_path(tsegs, imp.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g))
                    else {
                        continue;
                    };
                    let val_te_opt = imp
                        .block
                        .where_assoc_bounds
                        .iter()
                        .find_map(|(_, _, aname, te)| (aname == "Validity").then_some(te))
                        .or_else(|| {
                            imp.block.generics.iter().find_map(|gp| match gp {
                                GenericParam::Type { assoc_bounds, .. } => assoc_bounds
                                    .iter()
                                    .find_map(|(_, aname, te)| (aname == "Validity").then_some(te)),
                                _ => None,
                            })
                        });
                    if let Some(val_te) = val_te_opt
                        && let Ok(val_ty) = self.sema.resolve_type(val_te, imp.mod_id, None)
                    {
                        let inv_tup = self.sema.types.intern_tuple(vec![TY_UNIT, TY_UNIT, val_ty]);
                        if let Ok(ptr_hint) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(TY_UNIT), MonoArg::Type(inv_tup)],
                            span,
                        ) {
                            recv_exp = Some(ptr_hint);
                            break;
                        }
                    }
                }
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
        if recv_exp.is_none()
            && method == "map"
            && ty_args.is_empty()
            && args.len() == 1
            && let Some(exp_ty) = expected
            && let Some(it_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self.sema.resolve_assoc_type(exp_ty, Some(it_tid), "Item")
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && let Some(in_ty) = cparams[0]
                .ty
                .as_ref()
                .filter(|te| !super::type_expr_has_infer(te))
                .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                .or_else(|| self.infer_closure_param_ty_from_ret(&cparams[0].pat, cbody, item_ty))
            && let Some(rh) = self.infer_iter_expr_hint(receiver, in_ty)
        {
            recv_exp = Some(rh);
        }
        if recv_exp.is_none()
            && ty_args.is_empty()
            && let ExprKind::Array(es) = &receiver.kind
            && (es.is_empty()
                || (es.iter().all(is_untyped_int_expr)
                    && !matches!(
                        method,
                        "iter"
                            | "iter_mut"
                            | "into_iter"
                            | "len"
                            | "is_empty"
                            | "as_slice"
                            | "as_mut_slice"
                            | "as_ptr"
                            | "as_mut_ptr"
                            | "clone"
                            | "to_vec"
                            | "contains"
                            | "starts_with"
                            | "ends_with"
                            | "split"
                            | "first"
                            | "last"
                            | "get"
                            | "get_mut"
                            | "swap"
                            | "reverse"
                            | "sort"
                            | "chunks"
                            | "windows"
                            | "copy_from_slice"
                            | "clone_from_slice"
                            | "fill"
                            | "map"
                    )))
        {
            // Empty or untyped-int array literal calling a slice trait method,
            // e.g. `[].trim()`, `[].as_bstr()`, `[1, 2, 3].contains_slice(...)`.
            let only_int_elem = !es.is_empty();
            self.sema.sync_trait_impl_index();
            let mut in_scope_tids: Vec<TraitId> = Vec::new();
            let mut mcur = Some(self.mod_id);
            while let Some(mid) = mcur {
                for &tid in self.sema.modules[mid].traits.values() {
                    if !in_scope_tids.contains(&tid) {
                        in_scope_tids.push(tid);
                    }
                }
                if !self.sema.modules[mid].is_transparent_scope {
                    break;
                }
                mcur = self.sema.modules[mid].parent;
            }
            let find_unique_slice_elem = |only_in_scope: bool| -> Option<TypeId> {
                let mut uniq: Option<TypeId> = None;
                for imp in &self.sema.trait_impls {
                    let Some(tid) = imp.trait_id else {
                        continue;
                    };
                    if only_in_scope && !in_scope_tids.contains(&tid) {
                        continue;
                    }
                    let Some(rt) = imp.resolved_target else {
                        continue;
                    };
                    let TypeKind::Slice(elem) = *self.sema.types.get(rt) else {
                        continue;
                    };
                    if self.sema.types.is_unsized(elem)
                        || (only_int_elem && !self.sema.types.is_int(elem))
                    {
                        continue;
                    }
                    let has_m = self.sema.traits[tid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                        || imp
                            .block
                            .items
                            .iter()
                            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method));
                    if !has_m {
                        continue;
                    }
                    if let Some(prev) = uniq {
                        if prev != elem {
                            return None;
                        }
                    } else {
                        uniq = Some(elem);
                    }
                }
                uniq
            };
            let matched_elem = if only_int_elem {
                find_unique_slice_elem(true)
            } else {
                find_unique_slice_elem(true).or_else(|| find_unique_slice_elem(false))
            };
            if let Some(elem) = matched_elem {
                recv_exp = Some(self.sema.types.intern_array(elem, es.len() as u64));
            }
        }
        if recv_exp.is_none()
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(exp_ty) = expected
            && let Some((exp_gid, exp_margs)) = self.sema.mono_type_origin.get(&exp_ty).cloned()
            && exp_margs.len() == 1
            && let MonoArg::Type(val_ty) = exp_margs[0]
            && !self.sema.types.is_unsized(val_ty)
            && let ExprKind::Call {
                callee: rcallee,
                args: rargs,
            } = &receiver.kind
            && rargs.len() == 1
            && expr_needs_inference_hint(&rargs[0])
            && let ExprKind::Path {
                segs: rsegs,
                parent_ty_args: rpta,
                ty_args: rta,
            } = &rcallee.kind
            && rpta.is_empty()
            && rta.is_empty()
            && let Some(raw_sgid) = self.sema.resolve_generic_type_path(rsegs, self.mod_id)
        {
            // E.g. `Just(vec![]).sboxed()` expecting `SBoxedStrategy<Vec<u8>>` where
            // `impl<T> Strategy for Just<T> { type Value = T; }` and `fn sboxed(self) -> SBoxedStrategy<Self::Value>`.
            let sgid = self.unwrap_generic_type_alias(raw_sgid);
            let is_1param_tuple_struct = {
                let tpl = &self.sema.generic_types[sgid.0 as usize];
                tpl.generics.len() == 1
                    && matches!(
                        &tpl.kind,
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd)
                            if matches!(&sd.kind, StructKind::Tuple(fs) if fs.len() == 1)
                    )
            };
            if is_1param_tuple_struct {
                self.sema.sync_trait_impl_index();
                let exp_ugid = self.unwrap_generic_type_alias(exp_gid);
                let mut matched_assoc = false;
                for imp in &self.sema.trait_impls {
                    let Some(tid) = imp.trait_id else {
                        continue;
                    };
                    let TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } = &imp.block.target.kind
                    else {
                        continue;
                    };
                    if targs.len() != 1
                        || self
                            .sema
                            .resolve_generic_type_path(tsegs, imp.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(sgid)
                    {
                        continue;
                    }
                    let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: gsegs,
                                args: gargs,
                            },
                        ..
                    }) = &targs[0]
                    else {
                        continue;
                    };
                    if gsegs.len() != 1 || !gargs.is_empty() {
                        continue;
                    }
                    let tr = &self.sema.traits[tid.0 as usize];
                    let ret_te_opt = tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == method => f.ret.as_ref(),
                        _ => None,
                    });
                    let Some(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: r_segs,
                                args: r_args,
                            },
                        ..
                    }) = ret_te_opt
                    else {
                        continue;
                    };
                    if r_args.len() != 1
                        || self
                            .sema
                            .resolve_generic_type_path(r_segs, tr.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            != Some(exp_ugid)
                    {
                        continue;
                    }
                    if let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: asegs,
                                args: aargs,
                            },
                        ..
                    }) = &r_args[0]
                        && asegs.len() == 2
                        && asegs[0] == "Self"
                        && aargs.is_empty()
                    {
                        let assoc_name = &asegs[1];
                        let maps_to_t = imp.block.items.iter().any(|it| {
                            matches!(
                                &it.kind,
                                ItemKind::TypeAlias { name, ty: TypeExpr { kind: TypeExprKind::Path { segs: ts, args: ta }, .. }, .. }
                                    if name == assoc_name && ts.len() == 1 && ta.is_empty() && ts[0] == gsegs[0]
                            )
                        });
                        if maps_to_t {
                            matched_assoc = true;
                            break;
                        }
                    }
                }
                if matched_assoc
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        sgid,
                        vec![MonoArg::Type(val_ty)],
                        receiver.span,
                    )
                {
                    recv_exp = Some(rt);
                }
            }
        }
        if recv_exp.is_none() && is_untyped_int_expr(receiver) {
            recv_exp = self.infer_int_ty_for_method(method);
        }
        if recv_exp.is_none()
            && self.try_ok_hint.is_none()
            && let Some(ok_ty) = map_recv_try_ok
        {
            self.try_ok_hint = Some(ok_ty);
        }
        recv_exp
    }

    pub(super) fn infer_collect_elem_ty(
        &mut self,
        receiver: &Expr,
        ty_args: &[GenericArg],
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let target_b = expected.or_else(|| {
            if let Some(GenericArg::Type(te)) = ty_args.first() {
                if !super::ast_util::type_expr_has_infer(te) {
                    return self.sema.resolve_type(te, self.mod_id, self.self_ty).ok();
                }
                if let Some(ok_ty) = self.try_ok_hint
                    && let TypeExprKind::Path { segs, .. } = &te.kind
                    && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let gid = self.unwrap_generic_type_alias(raw_gid);
                    if Some(gid) == self.sema.core_option_gid() {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(ok_ty)],
                                receiver.span,
                            )
                            .ok();
                    }
                    if Some(gid) == self.sema.core_result_gid() {
                        let mut eff_ok_ty = ok_ty;
                        if let TypeExprKind::Path { args: targs, .. } = &te.kind
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ok_segs, .. },
                                ..
                            })) = targs.first()
                            && let Some(ok_gid) = self
                                .sema
                                .resolve_generic_type_path(ok_segs, self.mod_id)
                                .map(|g| self.unwrap_generic_type_alias(g))
                            && self.sema.mono_type_origin.get(&eff_ok_ty).map(|(g, _)| *g)
                                != Some(ok_gid)
                        {
                            if Some(ok_gid) == self.sema.core_vec_gid() {
                                let inner_sl =
                                    self.sema.types.deref_inner(eff_ok_ty).unwrap_or(eff_ok_ty);
                                if let TypeKind::Slice(el) = *self.sema.types.get(inner_sl)
                                    && !self.sema.types.is_unsized(el)
                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                        ok_gid,
                                        vec![MonoArg::Type(el)],
                                        receiver.span,
                                    )
                                {
                                    eff_ok_ty = vty;
                                } else {
                                    return None;
                                }
                            } else {
                                return None;
                            }
                        }
                        let alias_err = if raw_gid != gid
                            && let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) =
                                self.sema.generic_types[raw_gid.0 as usize].kind.clone()
                            && let alias_mod = self.sema.generic_types[raw_gid.0 as usize].mod_id
                            && let TypeExprKind::Path { args: aargs, .. } = &aliased.kind
                            && let Some(GenericArg::Type(err_te)) = aargs.get(1)
                            && !super::ast_util::type_expr_has_infer(err_te)
                        {
                            self.sema.resolve_type(err_te, alias_mod, None).ok()
                        } else {
                            None
                        };
                        let skip_ret_err_hint = alias_err.is_none()
                            && matches!(
                                &receiver.kind,
                                ExprKind::MethodCall { method: rm, args: rargs, .. }
                                    if rm == "map"
                                        && rargs.len() == 1
                                        && matches!(
                                            &rargs[0].kind,
                                            ExprKind::Closure { body, .. }
                                                if !super::expr_needs_inference_hint(body)
                                                    && !self.expr_has_unbound_generic_ret(body)
                                        )
                            );
                        let map_and_then_err: Option<TypeId> = if alias_err.is_none()
                            && let ExprKind::MethodCall {
                                receiver: map_recv,
                                method: rm,
                                args: rargs,
                                ..
                            } = &receiver.kind
                            && rm == "map"
                            && rargs.len() == 1
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &rargs[0].kind
                            && cparams.len() == 1
                            && let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[0].pat.kind
                            && let ExprKind::MethodCall {
                                receiver: at_recv,
                                method: at_m,
                                ..
                            } = &cbody.kind
                            && matches!(at_m.as_str(), "and_then" | "map")
                            && super::is_var_path(at_recv, pname)
                            && let Some(item_ty) = self
                                .quick_infer_expr_ty(map_recv)
                                .and_then(|mr_ty| {
                                    let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                                    self.sema.resolve_assoc_type(mr_ty, Some(it_tid), "Item")
                                })
                                .or_else(|| self.infer_for_iter_elem_ty(map_recv, false))
                            && let TypeKind::Enum(iet) = self.sema.types.get(item_ty)
                        {
                            iet.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        };
                        let err_ty = if skip_ret_err_hint {
                            None
                        } else {
                            alias_err
                                .or(map_and_then_err)
                                .or(self.try_err_hint)
                                .or_else(|| {
                                    if !self.is_inferring_ret
                                        && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                                    {
                                        et.variants
                                            .iter()
                                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                                            .map(|v| v.fields[0].ty)
                                    } else {
                                        None
                                    }
                                })
                        }?;
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(eff_ok_ty), MonoArg::Type(err_ty)],
                                receiver.span,
                            )
                            .ok();
                    }
                }
            }
            None
        })?;
        if let Some(elem) = self.sema.vec_elem_ty(target_b) {
            return Some(elem);
        }
        if let Some(bi) = self.sema.box_inner_ty(target_b)
            && let TypeKind::Slice(elem) = *self.sema.types.get(bi)
        {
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
            let mut has_generic_fi = false;
            self.sema.sync_trait_impl_index();
            let fi_idxs = self.sema.collect_trait_impl_candidates(fi_tid, target_b);
            for idx in fi_idxs {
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
                } else if !imp_block.generics.is_empty()
                    && !matches!(
                        &imp_block.target.kind,
                        TypeExprKind::Path { segs, .. }
                            if segs.len() == 1
                                && imp_block.generics.iter().any(|g| {
                                    matches!(g, GenericParam::Type { name, .. } if name == &segs[0])
                                })
                    )
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &imp_block.target,
                        target_b,
                        &imp_block.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        None,
                    );
                    if self.try_resolve_under(
                        &imp_block.target,
                        imp_mod,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    ) == Some(target_b)
                    {
                        has_generic_fi = true;
                    }
                }
            }
            if cands.len() == 1 {
                return Some(cands[0]);
            }
            if cands.is_empty() && has_generic_fi {
                return None;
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

    pub(in crate::rust::sema) fn check_iter_expr_with_item_hint(
        &mut self,
        expr: &Expr,
        item_ty: TypeId,
    ) -> Result<HirExpr, RustError> {
        let skip_iter_hint = matches!(
            &expr.kind,
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if ty_args.is_empty()
                && ((method == "map"
                    && args.len() == 1
                    && matches!(&args[0].kind, ExprKind::Closure { .. }))
                    || (method == "into_iter"
                        && args.is_empty()
                        && matches!(&receiver.kind, ExprKind::Array(es) if !es.is_empty())))
        );
        if !skip_iter_hint && let Some(hint) = self.infer_iter_expr_hint(expr, item_ty) {
            return self.check_expr(expr, Some(hint));
        }
        if let ExprKind::Try(try_inner) = &expr.kind {
            let mut inner_cur = try_inner.as_ref();
            while let ExprKind::MethodCall {
                receiver: mr,
                method: mm,
                args: margs,
                ..
            } = &inner_cur.kind
                && matches!(mm.as_str(), "map_err" | "inspect_err" | "context")
                && margs.len() == 1
            {
                inner_cur = mr;
            }
            if let ExprKind::MethodCall {
                method: qm,
                args: qargs,
                ..
            } = &inner_cur.kind
                && qm == "query_map"
                && qargs.len() == 2
                && matches!(qargs[1].kind, ExprKind::Closure { .. })
            {
                let prev_ci = self.expected_closure_iter_item.replace(item_ty);
                let res = self.check_expr(expr, None);
                self.expected_closure_iter_item = prev_ci;
                return res;
            }
        }
        if let ExprKind::MethodCall {
            receiver,
            method: sm,
            ty_args: sta,
            args: sargs,
        } = &expr.kind
            && sm == "into_iter"
            && sta.is_empty()
            && sargs.is_empty()
            && let ExprKind::Try(inner) = &receiver.kind
            && let ExprKind::MethodCall {
                receiver: col_recv,
                method: cm,
                ty_args: cta,
                args: cargs,
            } = &inner.kind
            && cm == "collect"
            && cargs.is_empty()
            && cta.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    },
                ..
            }) = &cta[0]
            && let Some(res_gid) = self.sema.core_result_gid()
            && self
                .sema
                .resolve_generic_type_path(rsegs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == Some(res_gid)
            && let Some(GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: vsegs,
                        args: vargs,
                    },
                ..
            })) = rargs.first()
            && let Some(vec_gid) = self.sema.core_vec_gid()
            && self
                .sema
                .resolve_generic_type_path(vsegs, self.mod_id)
                .map(|g| self.unwrap_generic_type_alias(g))
                == Some(vec_gid)
            && vargs.len() == 1
            && matches!(&vargs[0], GenericArg::Type(t) if super::ast_util::type_expr_has_infer(t))
            && !self.sema.types.is_unsized(item_ty)
        {
            let err_ty_opt = if let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty) {
                et.variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
            } else {
                None
            };
            if let Some(err_ty) = err_ty_opt
                && let Ok(res_item_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(item_ty), MonoArg::Type(err_ty)],
                    inner.span,
                )
                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                    vec_gid,
                    vec![MonoArg::Type(item_ty)],
                    inner.span,
                )
                && let Ok(res_vec_ty) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(vec_ty), MonoArg::Type(err_ty)],
                    inner.span,
                )
            {
                let h_col_recv = self.check_iter_expr_with_item_hint(col_recv, res_item_ty)?;
                let h_col = self.check_method_call_on_hir(
                    h_col_recv,
                    col_recv.span,
                    cm,
                    &[],
                    cargs,
                    Some(res_vec_ty),
                    inner.span,
                    0,
                )?;
                let h_try = self.check_try_on_hir(h_col, receiver.span)?;
                return self.check_method_call_on_hir(
                    h_try,
                    receiver.span,
                    sm,
                    sta,
                    sargs,
                    None,
                    expr.span,
                    0,
                );
            }
            let prev_tok = self.try_ok_hint.replace(item_ty);
            let res = self.check_expr(expr, None);
            self.try_ok_hint = prev_tok;
            return res;
        }
        if let ExprKind::MethodCall {
            receiver,
            method: sm,
            ty_args: sta,
            args: sargs,
        } = &expr.kind
            && sm == "into_iter"
            && sta.is_empty()
            && sargs.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::Try(inner)
                    if matches!(
                        &inner.kind,
                        ExprKind::MethodCall { method: pm, ty_args: pta, .. }
                            if pm == "parse_terminated" && pta.is_empty()
                    )
            )
        {
            let prev_tok = self.try_ok_hint.replace(item_ty);
            let res = self.check_expr(expr, None);
            self.try_ok_hint = prev_tok;
            return res;
        }
        if let ExprKind::MethodCall {
            receiver,
            method: sm,
            ty_args: sta,
            args: sargs,
        } = &expr.kind
            && sm == "into_iter"
            && sta.is_empty()
            && sargs.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        super::ast_util::is_var_path(t, "__v")
                            || super::ast_util::is_var_path(t, "__vec_lit")
                            || super::ast_util::is_var_path(t, "__vec_buf")
                    })
            )
            && !self.sema.types.is_unsized(item_ty)
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(item_ty)],
                receiver.span,
            )
        {
            let hvec = self.check_expr(receiver, Some(vec_ty))?;
            return self.check_method_call_on_hir(
                hvec,
                receiver.span,
                sm,
                sta,
                sargs,
                None,
                expr.span,
                0,
            );
        }
        if let ExprKind::MethodCall {
            receiver,
            method: sm,
            ty_args: sta,
            args: sargs,
        } = &expr.kind
            && sm == "sample_iter"
            && sta.is_empty()
            && sargs.len() == 1
        {
            let hrecv = self.check_expr(receiver, None)?;
            let rty = self.sema.types.deref_inner(hrecv.ty).unwrap_or(hrecv.ty);
            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                self.sema.find_trait_impl_method(rty, "sample_iter", None)
                && fdecl.generics.len() >= 2
                && let Some(ref ret_te) = fdecl.ret
                && let Some(d_ty) = self.quick_infer_expr_ty(&sargs[0])
            {
                let mut inf_t = imp_subst.types.clone();
                if let GenericParam::Type { name: t0, .. } = &fdecl.generics[0] {
                    inf_t.insert(t0.clone(), item_ty);
                }
                if let GenericParam::Type { name: t1, .. } = &fdecl.generics[1] {
                    inf_t.insert(t1.clone(), d_ty);
                }
                if let Some(dist_iter_ty) = self.try_resolve_under(
                    ret_te,
                    fn_mod,
                    Some(rty),
                    Some(&imp_subst),
                    &inf_t,
                    &BTreeMap::new(),
                ) {
                    return self.check_method_call_on_hir(
                        hrecv,
                        receiver.span,
                        sm,
                        sta,
                        sargs,
                        Some(dist_iter_ty),
                        expr.span,
                        0,
                    );
                }
            }
        }
        if let ExprKind::Call { callee, args } = &expr.kind
            && args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(cname) = segs.last().map(String::as_str)
            && matches!(cname, "from_fn" | "once_with")
        {
            let ret_ty = if cname == "once_with" {
                Some(item_ty)
            } else {
                self.sema.core_option_gid().and_then(|opt_gid| {
                    self.sema
                        .instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(item_ty)],
                            expr.span,
                        )
                        .ok()
                })
            };
            if let Some(rt) = ret_ty {
                let saved = self.expected_closure_sig.replace((Vec::new(), Some(rt)));
                let res = self.check_expr(expr, None);
                self.expected_closure_sig = saved;
                return res;
            }
        }
        if let ExprKind::MethodCall {
            receiver,
            method: fm,
            ty_args: fta,
            args: fargs,
        } = &expr.kind
            && fm == "flatten"
            && fta.is_empty()
            && fargs.is_empty()
            && matches!(
                &receiver.kind,
                ExprKind::Call { callee, args }
                    if args.len() == 1
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. }
                                if matches!(segs.last().map(String::as_str), Some("once_with" | "once" | "from_fn"))
                        )
            )
            && !self.sema.types.is_unsized(item_ty)
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                opt_gid,
                vec![MonoArg::Type(item_ty)],
                expr.span,
            )
        {
            let hrecv = self.check_iter_expr_with_item_hint(receiver, opt_ty)?;
            return self.check_method_call_on_hir(
                hrecv,
                receiver.span,
                fm,
                fta,
                fargs,
                None,
                expr.span,
                0,
            );
        }
        if let ExprKind::IfLet {
            pat,
            scrutinee,
            then_blk,
            else_expr: Some(ee),
        } = &expr.kind
            && then_blk.stmts.is_empty()
            && let Some(then_tail) = then_blk.tail.as_deref()
            && let Some(else_tail) = match &ee.kind {
                ExprKind::Block { block, .. } if block.stmts.is_empty() => block.tail.as_deref(),
                _ => Some(ee.as_ref()),
            }
            && let (
                ExprKind::Call {
                    callee: lc,
                    args: la,
                },
                ExprKind::Call {
                    callee: rc,
                    args: ra,
                },
            ) = (&then_tail.kind, &else_tail.kind)
            && la.len() == 1
            && ra.len() == 1
            && let (
                ExprKind::Path {
                    segs: lsegs,
                    parent_ty_args: lp,
                    ty_args: lt,
                },
                ExprKind::Path {
                    segs: rsegs,
                    parent_ty_args: rp,
                    ty_args: rt,
                },
            ) = (&lc.kind, &rc.kind)
            && lp.is_empty()
            && lt.is_empty()
            && rp.is_empty()
            && rt.is_empty()
            && let Some((egid, lv)) = self
                .sema
                .resolve_generic_enum_variant_path(lsegs, self.mod_id)
            && let Some((egid2, rv)) = self
                .sema
                .resolve_generic_enum_variant_path(rsegs, self.mod_id)
            && egid == egid2
            && lv != rv
            && lv < 2
            && rv < 2
            && self.sema.generic_types[egid.0 as usize].generics.len() == 2
        {
            let hs = self.check_expr(scrutinee, None)?;
            let sty = hs.ty;
            self.push_scope();
            let hpat = self.check_pat(pat, sty)?;
            let hl = self.check_iter_expr_with_item_hint(&la[0], item_ty);
            self.pop_scope();
            let hl = hl?;
            let hr = self.check_iter_expr_with_item_hint(&ra[0], item_ty)?;
            let margs = if lv == 0 {
                vec![MonoArg::Type(hl.ty), MonoArg::Type(hr.ty)]
            } else {
                vec![MonoArg::Type(hr.ty), MonoArg::Type(hl.ty)]
            };
            let either_ty = self
                .sema
                .instantiate_generic_type_mono(egid, margs, expr.span)?;
            let (ldisc, rdisc) = match self.sema.types.get(either_ty) {
                TypeKind::Enum(et) => (
                    et.variants.get(lv).map_or(lv as i128, |v| v.discriminant),
                    et.variants.get(rv).map_or(rv as i128, |v| v.discriminant),
                ),
                _ => (lv as i128, rv as i128),
            };
            let then_expr = HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: lv,
                    discriminant: ldisc,
                    fields: vec![(0, hl)],
                },
                ty: either_ty,
                span: then_tail.span,
            };
            let else_body = HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: rv,
                    discriminant: rdisc,
                    fields: vec![(0, hr)],
                },
                ty: either_ty,
                span: else_tail.span,
            };
            return Ok(HirExpr {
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
                                span: expr.span,
                            },
                            guard: None,
                            body: else_body,
                            span: ee.span,
                        },
                    ],
                    drop_before_else: true,
                },
                ty: either_ty,
                span: expr.span,
            });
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
        if let ExprKind::Match { arms, .. } = &expr.kind
            && let Some(inner_elem) = self.sema.types.deref_inner(item_ty)
            && self.sema.types.is_numeric(inner_elem)
            && arms.iter().any(|a| {
                matches!(
                    &a.body.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: sub,
                    } if matches!(
                        &sub.kind,
                        ExprKind::Array(_) | ExprKind::ArrayRepeat { .. } | ExprKind::Index { .. }
                    )
                )
            })
        {
            let sl = self.sema.types.intern_slice(inner_elem);
            let sl_ref = self.sema.types.intern_ref(false, sl);
            return self.check_expr(expr, Some(sl_ref));
        }
        if let ExprKind::Block {
            block, label: None, ..
        } = &expr.kind
            && block.stmts.is_empty()
            && let Some(tail_e) = block.tail.as_deref()
        {
            return self.check_iter_expr_with_item_hint(tail_e, item_ty);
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
                    params[0]
                        .ty
                        .as_ref()
                        .filter(|te| !super::type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            self.infer_closure_param_ty_from_ret(&params[0].pat, body, item_ty)
                        })
                        .or_else(|| {
                            if matches!(receiver.kind, ExprKind::Range { .. })
                                && let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &params[0].pat.kind
                            {
                                self.scan_expr_for_var_hint(pname, body)
                                    .filter(|&t| !self.sema.types.is_unsized(t))
                            } else {
                                None
                            }
                        })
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
                let map_exp = if self
                    .sema
                    .mono_type_origin
                    .get(&hrecv.ty)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    self.sema
                        .instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(item_ty)],
                            expr.span,
                        )
                        .ok()
                } else if let TypeKind::Array { len, .. } = *self.sema.types.get(hrecv.ty) {
                    Some(self.sema.types.intern_array(item_ty, len))
                } else {
                    None
                };
                let res = self.check_method_call_on_hir(
                    hrecv,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    map_exp,
                    expr.span,
                    0,
                );
                self.expected_closure_sig = prev_csig;
                return res;
            }
            if method == "filter_map"
                && args.len() == 1
                && !self.sema.types.is_unsized(item_ty)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_item_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    expr.span,
                )
            {
                let hrecv = self.check_expr(receiver, None)?;
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((Vec::new(), Some(opt_item_ty)));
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
            if method == "scan"
                && args.len() == 2
                && !self.sema.types.is_unsized(item_ty)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_item_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    expr.span,
                )
            {
                let hrecv = self.check_expr(receiver, None)?;
                let prev_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = Some((Vec::new(), Some(opt_item_ty)));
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
            if method == "flat_map"
                && args.len() == 1
                && let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.len() == 1
            {
                let in_item_hint = if let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                    && ts.elems.len() == 2
                    && let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &params[0].pat.kind
                    && let ExprKind::MethodCall {
                        receiver: z_recv,
                        method: zm,
                        args: zargs,
                        ..
                    } = &body.kind
                    && zm == "zip"
                    && zargs.len() == 1
                    && let ExprKind::Call {
                        callee: rc,
                        args: rargs,
                    } = &z_recv.kind
                    && rargs.len() == 1
                    && super::ast_util::is_var_path(&rargs[0], pname)
                    && let ExprKind::Path { segs: rsegs, .. } = &rc.kind
                    && matches!(rsegs.last().map(String::as_str), Some("repeat" | "once"))
                {
                    Some(ts.elems[0])
                } else if let PatKind::Ident {
                    name: pname,
                    subpat: None,
                    ..
                } = &params[0].pat.kind
                    && (matches!(
                        &body.kind,
                        ExprKind::Array(es)
                            if !es.is_empty()
                                && es.iter().any(|e| super::ast_util::is_var_path(e, pname))
                    ) || matches!(
                        &body.kind,
                        ExprKind::Call { callee, args: cargs }
                            if !cargs.is_empty()
                                && super::ast_util::is_var_path(&cargs[0], pname)
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(
                                            segs.last().map(String::as_str),
                                            Some("repeat_n" | "repeat" | "once")
                                        )
                                )
                    ))
                {
                    Some(item_ty)
                } else if let PatKind::Tuple {
                    elems: pat_elems,
                    rest_pos: None,
                } = &params[0].pat.kind
                    && pat_elems.len() >= 2
                    && let ExprKind::Call {
                        callee: rc,
                        args: rargs,
                    } = &body.kind
                    && !rargs.is_empty()
                    && let ExprKind::Path { segs: rsegs, .. } = &rc.kind
                    && matches!(
                        rsegs.last().map(String::as_str),
                        Some("repeat_n" | "repeat" | "once")
                    )
                    && let Some(item_slot) = pat_elems.iter().position(|pe| {
                        matches!(
                            &pe.kind,
                            PatKind::Ident { name: pn, subpat: None, .. }
                                if super::ast_util::is_var_path(&rargs[0], pn)
                        )
                    })
                    && let ExprKind::MethodCall {
                        receiver: arr_recv,
                        method: im,
                        args: iargs,
                        ..
                    } = &receiver.kind
                    && im == "into_iter"
                    && iargs.is_empty()
                    && let ExprKind::Array(arr_es) = &arr_recv.kind
                    && let Some(Expr {
                        kind: ExprKind::Tuple(first_tup),
                        ..
                    }) = arr_es.first()
                    && first_tup.len() == pat_elems.len()
                {
                    let mut tup_tys = Vec::with_capacity(pat_elems.len());
                    let mut ok = true;
                    for (slot_idx, slot_e) in first_tup.iter().enumerate() {
                        if slot_idx == item_slot {
                            tup_tys.push(item_ty);
                        } else if let Some(st) = self.quick_infer_expr_ty(slot_e) {
                            tup_tys.push(st);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    ok.then(|| self.sema.types.intern_tuple(tup_tys))
                } else {
                    None
                };
                let hrecv = if let Some(in_ty) = in_item_hint {
                    self.check_iter_expr_with_item_hint(receiver, in_ty)?
                } else {
                    self.check_expr(receiver, None)?
                };
                let prev_ci = self.expected_closure_iter_item.replace(item_ty);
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
                self.expected_closure_iter_item = prev_ci;
                return res;
            }
            if method == "iter"
                && args.is_empty()
                && ty_args.is_empty()
                && let ExprKind::Field {
                    base: chunks_call,
                    field: FieldName::Index(0),
                } = &receiver.kind
                && let ExprKind::MethodCall {
                    receiver: slice_expr,
                    method: cm,
                    ty_args: cta,
                    args: cargs,
                } = &chunks_call.kind
                && cm == "as_chunks"
                && cta.is_empty()
                && cargs.is_empty()
                && let Some(arr_ty) = self.sema.types.deref_inner(item_ty).or(Some(item_ty))
                && let TypeKind::Array { elem: arr_elem, .. } = self.sema.types.get(arr_ty).clone()
            {
                let arr_slice = self.sema.types.intern_slice(arr_ty);
                let arr_slice_ref = self.sema.types.intern_ref(false, arr_slice);
                let elem_slice = self.sema.types.intern_slice(arr_elem);
                let elem_slice_ref = self.sema.types.intern_ref(false, elem_slice);
                let chunks_exp = self
                    .sema
                    .types
                    .intern_tuple(vec![arr_slice_ref, elem_slice_ref]);
                let h_chunks = self.check_expr(chunks_call, Some(chunks_exp))?;
                let _ = slice_expr;
                let h_field = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(h_chunks),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: arr_slice_ref,
                    span: receiver.span,
                };
                return self.check_method_call_on_hir(
                    h_field,
                    receiver.span,
                    method,
                    ty_args,
                    args,
                    None,
                    expr.span,
                    0,
                );
            }
            if method == "enumerate"
                && args.is_empty()
                && ty_args.is_empty()
                && let TypeKind::Tuple(ts) = self.sema.types.get(item_ty).clone()
                && ts.elems.len() == 2
            {
                let hrecv = self.check_iter_expr_with_item_hint(receiver, ts.elems[1])?;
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
            if matches!(method.as_str(), "cloned" | "copied") && args.is_empty() {
                let ref_item = self.sema.types.intern_ref(false, item_ty);
                let hrecv = self.check_iter_expr_with_item_hint(receiver, ref_item)?;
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
            if method == "iter"
                && args.is_empty()
                && let ExprKind::Array(es) = &receiver.kind
                && (es.is_empty()
                    || es.iter().any(|e| {
                        expr_needs_inference_hint(e) || self.expr_has_unbound_generic_ret(e)
                    }))
                && let Some(elem_ty) = self.sema.types.deref_inner(item_ty).or_else(|| {
                    let mut mcur = Some(self.mod_id);
                    while let Some(mid) = mcur {
                        for &tid in self.sema.modules[mid].traits.values() {
                            let has_by_val_iter = self.sema.traits[tid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == "iter"
                                                && f.params.len() == 1
                                                && matches!(
                                                    f.params.first(),
                                                    Some(FnParam::SelfParam { is_ref: false, .. })
                                                )
                                    )
                                });
                            if has_by_val_iter {
                                return Some(item_ty);
                            }
                        }
                        if !self.sema.modules[mid].is_transparent_scope {
                            break;
                        }
                        mcur = self.sema.modules[mid].parent;
                    }
                    None
                })
                && !self.sema.types.is_unsized(elem_ty)
            {
                let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
                let hrecv = self.check_expr(receiver, Some(arr_ty))?;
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
            if matches!(method.as_str(), "iter" | "iter_mut")
                && args.is_empty()
                && !self.sema.types.is_unsized(item_ty)
            {
                let (ref_mut_opt, arr_elems) = match &receiver.kind {
                    ExprKind::Array(es) if !es.is_empty() => (None, Some(es.as_slice())),
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: inner,
                    } => match &inner.kind {
                        ExprKind::Array(es) if !es.is_empty() => (Some(false), Some(es.as_slice())),
                        _ => (None, None),
                    },
                    ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: inner,
                    } => match &inner.kind {
                        ExprKind::Array(es) if !es.is_empty() => (Some(true), Some(es.as_slice())),
                        _ => (None, None),
                    },
                    _ => (None, None),
                };
                if let Some(es) = arr_elems
                    && es.iter().any(|e| {
                        is_untyped_int_expr(e)
                            || matches!(&e.kind, ExprKind::Tuple(ts) if ts.iter().any(is_untyped_int_expr))
                            || expr_needs_inference_hint(e)
                    })
                {
                    let elem_ty = self.sema.types.deref_inner(item_ty).unwrap_or(item_ty);
                    if !self.sema.types.is_unsized(elem_ty) {
                        let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
                        let recv_hint = match ref_mut_opt {
                            Some(m) => self.sema.types.intern_ref(m, arr_ty),
                            None => arr_ty,
                        };
                        let hrecv = self.check_expr(receiver, Some(recv_hint))?;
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
            }
            if method == "into_iter"
                && args.is_empty()
                && let ExprKind::Array(es) = &receiver.kind
                && !es.is_empty()
                && es.iter().any(|e| {
                    expr_needs_inference_hint(e)
                        || self.expr_has_unbound_generic_ret(e)
                        || self.quick_infer_expr_ty(e).is_none()
                })
                && !self.sema.types.is_unsized(item_ty)
            {
                let arr_ty = self.sema.types.intern_array(item_ty, es.len() as u64);
                let hrecv = self.check_expr(receiver, Some(arr_ty))?;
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
        if let ExprKind::Call { callee, args } = &expr.kind
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && !self.sema.types.is_unsized(item_ty)
            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
        {
            let (gf_mod, gf_decl) = {
                let gf = &self.sema.generic_fns[gfid.0 as usize];
                (gf.mod_id, gf.decl.clone())
            };
            if let Some(ref ret_te) = gf_decl.ret {
                let typed_params: Vec<&TypeExpr> = gf_decl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if typed_params.len() == args.len() {
                    let mut gf_inf_t = BTreeMap::new();
                    let mut gf_inf_c = BTreeMap::new();
                    let mut any_iter_bound = false;
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let item_te_opt = match &pte.kind {
                            TypeExprKind::ImplTrait { assoc_bounds, .. } => {
                                assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                    (an == "Item"
                                        && matches!(
                                            bp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ))
                                    .then_some(ate)
                                })
                            }
                            TypeExprKind::Path {
                                segs: ps, args: pa, ..
                            } if ps.len() == 1 && pa.is_empty() => {
                                gf_decl.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name: gn,
                                        assoc_bounds,
                                        ..
                                    } if gn == &ps[0] => {
                                        assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                            (an == "Item"
                                                && matches!(
                                                    bp.last().map(String::as_str),
                                                    Some("IntoIterator" | "Iterator")
                                                ))
                                            .then_some(ate)
                                        })
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(ate) = item_te_opt {
                            any_iter_bound = true;
                            self.sema.unify_type_expr(
                                ate,
                                item_ty,
                                &gf_decl.generics,
                                &mut gf_inf_t,
                                &mut gf_inf_c,
                                gf_mod,
                                None,
                            );
                        } else if let Some(at) = self.quick_infer_expr_ty(a) {
                            self.sema.unify_type_expr(
                                pte,
                                at,
                                &gf_decl.generics,
                                &mut gf_inf_t,
                                &mut gf_inf_c,
                                gf_mod,
                                None,
                            );
                        }
                    }
                    if any_iter_bound
                        && let Some(ret_ty) =
                            self.try_resolve_under(ret_te, gf_mod, None, None, &gf_inf_t, &gf_inf_c)
                        && self.sema.resolve_assoc_type(ret_ty, Some(iter_tid), "Item")
                            == Some(item_ty)
                    {
                        return self.check_expr(expr, Some(ret_ty));
                    }
                }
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
                        params[0]
                            .ty
                            .as_ref()
                            .filter(|te| !super::type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| {
                                self.infer_closure_param_ty_from_ret(&params[0].pat, body, item_ty)
                            })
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
                    let mut hrecv = self.check_iter_expr_with_item_hint(&args[0], ts.elems[0])?;
                    if self
                        .sema
                        .core_trait_id("iter", "Iterator")
                        .is_some_and(|itid| !self.sema.type_implements_trait(hrecv.ty, itid))
                    {
                        hrecv = self.check_method_call_on_hir(
                            hrecv,
                            args[0].span,
                            "into_iter",
                            &[],
                            &[],
                            None,
                            args[0].span,
                            0,
                        )?;
                    }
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
                    let mut hrecv = self.check_iter_expr_with_item_hint(&args[0], item_ty)?;
                    if self
                        .sema
                        .core_trait_id("iter", "Iterator")
                        .is_some_and(|itid| !self.sema.type_implements_trait(hrecv.ty, itid))
                    {
                        hrecv = self.check_method_call_on_hir(
                            hrecv,
                            args[0].span,
                            "into_iter",
                            &[],
                            &[],
                            None,
                            args[0].span,
                            0,
                        )?;
                    }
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
                if last == "repeat_n" {
                    let prev_arg0 = self.pending_arg0_hint.take();
                    self.pending_arg0_hint = Some(super::PendingArgHint::Type(item_ty));
                    let res = self.check_expr(expr, None);
                    self.pending_arg0_hint = prev_arg0;
                    return res;
                }
            }
            if args.is_empty()
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().map(String::as_str) == Some("empty")
                && !self.sema.types.is_unsized(item_ty)
                && let Some(core_mod) = self.sema.core_mod_id
                && let Some(&iter_mod) = self.sema.modules[core_mod].submodules.get("iter")
                && let Some(&egid) = self.sema.modules[iter_mod].generic_types.get("Empty")
                && let Ok(empty_ty) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(item_ty)],
                    expr.span,
                )
            {
                return self.check_expr(expr, Some(empty_ty));
            }
            if args.len() == 1 {
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && matches!(segs.last().map(String::as_str), Some("repeat" | "once"))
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
                    && matches!(
                        args[0].kind,
                        ExprKind::Closure { .. } | ExprKind::Path { .. }
                    )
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
        if let ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            args,
        } = &expr.kind
            && ty_args.is_empty()
            && (super::ast_util::expr_needs_inference_hint(receiver)
                || self.expr_has_unbound_generic_ret(receiver))
        {
            let mut recv_cand: Option<TypeId> = None;
            let mut multi = false;
            let n_ti = self.sema.trait_impls.len();
            for ti in 0..n_ti {
                let imp = &self.sema.trait_impls[ti];
                let Some(f_ret) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::Fn(f) if f.name == *method => f.ret.clone(),
                    _ => None,
                }) else {
                    continue;
                };
                let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &f_ret.kind
                else {
                    continue;
                };
                if !matches!(
                    rsegs.last().map(String::as_str),
                    Some("Option" | "Result" | "Vec")
                ) || rargs.is_empty()
                {
                    continue;
                }
                let GenericArg::Type(elem_te) = &rargs[0] else {
                    continue;
                };
                let imp_mod = imp.mod_id;
                let imp_gens = imp.block.generics.clone();
                let imp_target = imp.block.target.clone();
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                self.sema.unify_type_expr(
                    elem_te, item_ty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                );
                if inf_t.is_empty() && inf_c.is_empty() {
                    continue;
                }
                if let Some(rty) =
                    self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                {
                    if recv_cand.is_some_and(|prev| prev != rty) {
                        multi = true;
                        break;
                    }
                    recv_cand = Some(rty);
                }
            }
            if !multi
                && let Some(recv_hint) = recv_cand
                && let Ok(hrecv) = self.check_expr(receiver, Some(recv_hint))
            {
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
        if method == "chain"
            && args.len() == 1
            && self.pending_arg0_hint.is_none()
            && matches!(
                &args[0].kind,
                ExprKind::MethodCall { method: am, .. }
                    if matches!(
                        am.as_str(),
                        "map" | "filter_map" | "flat_map" | "chain" | "into_iter" | "iter"
                            | "cloned" | "copied" | "rev" | "flatten"
                    )
            )
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(rty, Some(iter_tid), "Item")
                .or(self.rpit_iter_item)
                .or(match self.pending_arg0_hint {
                    Some(super::PendingArgHint::IterItem(t)) => Some(t),
                    _ => None,
                })
            && !self.sema.types.is_unsized(item_ty)
        {
            let prev = self
                .pending_arg0_hint
                .replace(super::PendingArgHint::IterItem(item_ty));
            let res = self.check_method_call_on_hir(
                hrecv,
                recv_span,
                method,
                ty_args,
                args,
                expected,
                span,
                deref_depth,
            );
            self.pending_arg0_hint = prev;
            return res;
        }
        if method == "chain"
            && args.len() == 1
            && is_bare_none_path(&args[0])
            && matches!(
                self.pending_arg0_hint,
                None | Some(super::PendingArgHint::IterItem(_))
            )
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(rty, Some(iter_tid), "Item")
                .or(self.rpit_iter_item)
                .or(match self.pending_arg0_hint {
                    Some(super::PendingArgHint::IterItem(t)) => Some(t),
                    _ => None,
                })
            && !self.sema.types.is_unsized(item_ty)
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                ogid,
                vec![MonoArg::Type(item_ty)],
                args[0].span,
            )
        {
            let prev = self
                .pending_arg0_hint
                .replace(super::PendingArgHint::Type(opt_ty));
            let res = self.check_method_call_on_hir(
                hrecv,
                recv_span,
                method,
                ty_args,
                args,
                expected,
                span,
                deref_depth,
            );
            self.pending_arg0_hint = prev;
            return res;
        }
        if method == "chain"
            && args.len() == 1
            && matches!(
                self.pending_arg0_hint,
                None | Some(super::PendingArgHint::IterItem(_))
            )
            && let ExprKind::Call {
                callee,
                args: cargs,
            } = &args[0].kind
            && cargs.len() <= 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args: cta,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && cta.is_empty()
            && let Some(iter_fn) = segs.last().map(String::as_str)
            && matches!(iter_fn, "once" | "repeat" | "empty")
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self
                .sema
                .resolve_assoc_type(rty, Some(iter_tid), "Item")
                .or(self.rpit_iter_item)
                .or(match self.pending_arg0_hint {
                    Some(super::PendingArgHint::IterItem(t)) => Some(t),
                    _ => None,
                })
            && !self.sema.types.is_unsized(item_ty)
            && let Some(core_mod) = self.sema.core_mod_id
            && let Some(&iter_mod) = self.sema.modules[core_mod].submodules.get("iter")
            && let Some(ty_name) = match iter_fn {
                "once" => Some("Once"),
                "repeat" => Some("Repeat"),
                "empty" => Some("Empty"),
                _ => None,
            }
            && let Some(&igid) = self.sema.modules[iter_mod].generic_types.get(ty_name)
            && let Ok(iter_arg_ty) = self.sema.instantiate_generic_type_mono(
                igid,
                vec![MonoArg::Type(item_ty)],
                args[0].span,
            )
        {
            let prev = self
                .pending_arg0_hint
                .replace(super::PendingArgHint::Type(iter_arg_ty));
            let res = self.check_method_call_on_hir(
                hrecv,
                recv_span,
                method,
                ty_args,
                args,
                expected,
                span,
                deref_depth,
            );
            self.pending_arg0_hint = prev;
            return res;
        }

        let skip_inherent_for_type_param = {
            let vname_opt: Option<&str> = match &hrecv.kind {
                HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.as_str()),
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.as_str())
                }),
                HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } => match &inner.kind {
                    HirExprKind::Field { field_idx, .. } => {
                        self.captured_env.as_ref().and_then(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .map(|(n, _)| n.as_str())
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let callee_ret_assoc_matches = if let HirExprKind::CallDirect { callee, .. } =
                &hrecv.kind
                && let Some((owner_ty, owner_tids, ret_tids)) =
                    self.sema.fn_ret_assoc_bounds.get(callee).cloned()
                && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                    btids.iter().any(|bt| owner_tids.contains(bt))
                        && self
                            .sema
                            .subst_stack
                            .iter()
                            .rev()
                            .any(|s| s.types.get(gname) == Some(&owner_ty))
                }) {
                ret_tids.iter().any(|btid| {
                    self.sema.traits[btid.0 as usize]
                        .decl
                        .items
                        .iter()
                        .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method))
                        && (self.sema.type_implements_trait(rty, *btid)
                            || self.sema.type_implements_trait(base_rty, *btid))
                })
            } else {
                false
            };
            let callee_ret_ty_param_matches =
                if let HirExprKind::CallDirect { args: cargs, .. } = &hrecv.kind
                    && let Some(arg0) = cargs.first()
                {
                    let mut a0 = arg0;
                    while let HirExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                        expr: inner,
                    } = &a0.kind
                    {
                        a0 = inner;
                    }
                    let a0_is_tp = matches!(
                        &a0.kind,
                        HirExprKind::Local(lid)
                            if self.type_param_vars.contains(&self.locals[lid.0 as usize].name)
                    );
                    a0_is_tp
                        && (self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                            self.sema.subst_stack.iter().rev().any(|s| {
                                s.types.get(gname) == Some(&rty)
                                    || s.types.get(gname) == Some(&base_rty)
                            }) && btids.iter().any(|btid| {
                                self.sema.traits[btid.0 as usize]
                                    .decl
                                    .items
                                    .iter()
                                    .any(|it| {
                                        matches!(
                                            it,
                                            TraitItem::Fn(f)
                                                if f.name == method
                                                    && matches!(
                                                        f.params.first(),
                                                        Some(FnParam::SelfParam { .. })
                                                    )
                                        )
                                    })
                                    && (self.sema.type_implements_trait(rty, *btid)
                                        || self.sema.type_implements_trait(base_rty, *btid))
                            })
                        }) || [rty, base_rty].into_iter().any(|cand_ty| {
                            self.ty_trait_bound_hints
                                .get(&cand_ty)
                                .cloned()
                                .is_some_and(|hs| {
                                    hs.iter().any(|(btid, bargs)| {
                                        self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                            |it| {
                                                matches!(
                                                    it,
                                                    TraitItem::Fn(f)
                                                        if f.name == method
                                                            && matches!(
                                                                f.params.first(),
                                                                Some(FnParam::SelfParam { .. })
                                                            )
                                                )
                                            },
                                        ) && (self.sema.type_implements_trait(cand_ty, *btid)
                                            || (!bargs.is_empty()
                                                && self
                                                    .sema
                                                    .find_trait_impl_method_ex(
                                                        cand_ty,
                                                        method,
                                                        Some(*btid),
                                                        bargs,
                                                        true,
                                                    )
                                                    .is_some()))
                                    })
                                })
                        }))
                } else {
                    false
                };
            let field_ty_param_matches = {
                let mut cur_recv = &hrecv;
                let mut deref_count = 0usize;
                while let HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } = &cur_recv.kind
                {
                    cur_recv = inner;
                    deref_count += 1;
                }
                let captured_non_tp_local = matches!(
                    &cur_recv.kind,
                    HirExprKind::Field { field_idx, .. }
                        if self.captured_env.as_ref().is_some_and(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .is_some_and(|(vn, _)| !self.type_param_vars.contains(vn))
                        })
                );
                let recv_is_tp = (!captured_non_tp_local
                    && matches!(&cur_recv.kind, HirExprKind::Field { .. }))
                    || (deref_count > 0 && matches!(&cur_recv.kind, HirExprKind::Local(_)));
                recv_is_tp
                    && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                        self.sema.subst_stack.last().is_some_and(|s| {
                            s.types.get(gname) == Some(&rty)
                                || s.types.get(gname) == Some(&base_rty)
                        }) && btids.iter().any(|btid| {
                            self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == method
                                                && matches!(
                                                    f.params.first(),
                                                    Some(FnParam::SelfParam { .. })
                                                )
                                    )
                                })
                                && (self.sema.type_implements_trait(rty, *btid)
                                    || self.sema.type_implements_trait(base_rty, *btid))
                        })
                    })
            };
            callee_ret_assoc_matches
                || callee_ret_ty_param_matches
                || field_ty_param_matches
                || vname_opt.is_some_and(|vname| {
                    self.type_param_vars.contains(vname)
                        && self
                            .param_trait_bound_hints
                            .get(vname)
                            .cloned()
                            .is_some_and(|hints| {
                                hints.iter().any(|(btid, bargs)| {
                                    self.sema.traits[btid.0 as usize]
                                        .decl
                                        .items
                                        .iter()
                                        .any(|it| {
                                            matches!(
                                                it,
                                                TraitItem::Fn(f)
                                                    if f.name == method
                                                        && matches!(
                                                            f.params.first(),
                                                            Some(FnParam::SelfParam { .. })
                                                        )
                                            )
                                        })
                                        && (self.sema.type_implements_trait(rty, *btid)
                                            || self.sema.type_implements_trait(base_rty, *btid)
                                            || (!bargs.is_empty()
                                                && (self
                                                    .sema
                                                    .find_trait_impl_method_ex(
                                                        rty,
                                                        method,
                                                        Some(*btid),
                                                        bargs,
                                                        true,
                                                    )
                                                    .is_some()
                                                    || self
                                                        .sema
                                                        .find_trait_impl_method_ex(
                                                            base_rty,
                                                            method,
                                                            Some(*btid),
                                                            bargs,
                                                            true,
                                                        )
                                                        .is_some())))
                                })
                            })
                })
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
        let skip_slice_builtin_for_by_val_trait = {
            let recv_local_name: Option<&str> = match &hrecv.kind {
                HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.as_str()),
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.as_str())
                }),
                HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } => match &inner.kind {
                    HirExprKind::Field { field_idx, .. } => {
                        self.captured_env.as_ref().and_then(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .map(|(n, _)| n.as_str())
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let is_concrete_non_tp_local = recv_local_name
                .is_some_and(|vn| !self.type_param_vars.contains(vn))
                && (recv_local_name == Some("self")
                    || matches!(
                        method,
                        "len"
                            | "is_empty"
                            | "first"
                            | "last"
                            | "split_first"
                            | "split_last"
                            | "as_ptr"
                            | "as_mut_ptr"
                    ));
            matches!(
                &hrecv.kind,
                HirExprKind::Local(_) | HirExprKind::Field { .. }
            ) && !is_concrete_non_tp_local
        } && matches!(
            self.sema.types.get(hrecv.ty),
            TypeKind::Ref { inner, .. } if matches!(self.sema.types.get(*inner), TypeKind::Slice(_))
        ) && self
            .sema
            .find_trait_impl_method_ex(hrecv.ty, method, None, &[], true)
            .is_some_and(|(imp_idx, _, fdecl, ..)| {
                matches!(
                    fdecl.params.first(),
                    Some(FnParam::SelfParam { is_ref: false, .. })
                ) && self.sema.trait_impls[imp_idx].trait_id.is_some_and(|tid| {
                    let in_scope = self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .any(|&t| t == tid)
                        || self.sema.traits[tid.0 as usize].mod_id == self.mod_id
                        || self
                            .impl_trait_id
                            .is_some_and(|itid| self.sema.collect_supertraits(itid).contains(&tid));
                    let bound_on_ty_param = self
                        .ty_trait_bound_hints
                        .get(&hrecv.ty)
                        .is_some_and(|hs| hs.iter().any(|(bt, _)| *bt == tid))
                        || self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                            btids.contains(&tid)
                                && self
                                    .sema
                                    .subst_stack
                                    .iter()
                                    .rev()
                                    .any(|s| s.types.get(gname) == Some(&hrecv.ty))
                        })
                        || (matches!(
                            &hrecv.kind,
                            HirExprKind::Local(lid) if self.locals[lid.0 as usize].name == "self"
                        ) && self
                            .param_trait_bound_hints
                            .get("self")
                            .is_some_and(|hs| hs.iter().any(|(bt, _)| *bt == tid)))
                        || self.sema.subst_stack.last().is_some_and(|s| {
                            s.trait_bound_args.iter().any(|(pname, hs)| {
                                pname != "Self"
                                    && hs.iter().any(|(bt, _)| *bt == tid)
                                    && s.types.get(pname) == Some(&hrecv.ty)
                            })
                        });
                    in_scope && bound_on_ty_param
                })
            });
        if !skip_inherent_for_type_param
            && !skip_slice_builtin_for_by_val_trait
            && !(matches!(method, "get_unchecked" | "get_unchecked_mut") && args.is_empty())
            && !(method == "parse" && !args.is_empty())
            && (ty_args.is_empty()
                || matches!(
                    method,
                    "parse"
                        | "cast"
                        | "as_chunks"
                        | "as_chunks_mut"
                        | "as_rchunks"
                        | "as_rchunks_mut"
                        | "as_flattened_mut"
                        | "as_array"
                        | "as_array_mut"
                        | "as_mut_array"
                        | "align_to"
                        | "align_to_mut"
                        | "array_windows"
                        | "first_chunk"
                        | "first_chunk_mut"
                        | "last_chunk"
                        | "last_chunk_mut"
                        | "split_first_chunk"
                        | "split_first_chunk_mut"
                        | "split_last_chunk"
                        | "split_last_chunk_mut"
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
        let prefer_ref_trait_over_prim = if !self.sema.subst_stack.is_empty()
            && args.len() == 1
            && (self.sema.types.is_int(stripped_recv.ty)
                || self.sema.types.is_float(stripped_recv.ty))
            && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            && self.sema.types.deref_inner(a0_ty) == Some(stripped_recv.ty)
            && (self
                .find_ref_aware_trait_method(stripped_recv.ty, method, a0_ty, false)
                .is_some()
                || self
                    .ty_trait_bound_hints
                    .get(&stripped_recv.ty)
                    .cloned()
                    .is_some_and(|hs| {
                        hs.iter().any(|(btid, bargs)| {
                            self.sema
                                .find_trait_impl_method_ex(
                                    stripped_recv.ty,
                                    method,
                                    Some(*btid),
                                    bargs,
                                    true,
                                )
                                .is_some_and(|(_, _, fd, ..)| {
                                    matches!(
                                        fd.params.get(1),
                                        Some(FnParam::Typed { ty, .. })
                                            if matches!(ty.kind, TypeExprKind::Ref { .. })
                                    )
                                })
                        })
                    })
                || self
                    .sema
                    .find_trait_impl_method(stripped_recv.ty, method, None)
                    .is_some_and(|(_, _, fd, ..)| {
                        matches!(
                            fd.params.get(1),
                            Some(FnParam::Typed { ty, .. })
                                if matches!(ty.kind, TypeExprKind::Ref { .. })
                        )
                    })) {
            true
        } else {
            false
        };
        if !skip_inherent_for_type_param
            && !prefer_ref_trait_over_prim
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
            let skip_inh_for_target =
                skip_inherent_for_type_param || {
                    let target_base = self
                        .sema
                        .types
                        .deref_inner(target_self)
                        .unwrap_or(target_self);
                    [target_self, target_base].into_iter().any(|cand| {
                        self.assoc_ty_param_bounds.get(&cand).is_some_and(|btids| {
                            btids.iter().any(|btid| {
                                let trait_in_scope = self.sema.modules[self.mod_id]
                                    .traits
                                    .values()
                                    .any(|&t| t == *btid)
                                    || self.sema.traits[btid.0 as usize].mod_id == self.mod_id
                                    || self.sema.core_mod_id.is_some_and(|cm| {
                                        self.sema.traits[btid.0 as usize].mod_id == cm
                                    })
                                    || self.impl_trait_id.is_some_and(|itid| {
                                        self.sema.collect_supertraits(itid).contains(btid)
                                    });
                                trait_in_scope
                                    && self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                        |it| {
                                            matches!(
                                                it,
                                                TraitItem::Fn(f)
                                                    if f.name == method
                                                        && matches!(
                                                            f.params.first(),
                                                            Some(FnParam::SelfParam { .. })
                                                        )
                                            )
                                        },
                                    )
                                    && (self.sema.type_implements_trait(target_self, *btid)
                                        || self.sema.type_implements_trait(target_base, *btid))
                            })
                        })
                    })
                };
            // Check inherent methods on `target_self`, and also `&self`/`&mut self` inherent
            // methods on `*target_self` (exact receiver match without extra auto-ref/auto-deref).
            let mut inh_targets = if skip_inh_for_target || prefer_ref_trait_over_prim {
                Vec::new()
            } else {
                vec![(target_self, false)]
            };
            if !skip_inh_for_target
                && !prefer_ref_trait_over_prim
                && let TypeKind::Ref { inner, .. } = self.sema.types.get(target_self).clone()
                && !matches!(self.sema.types.get(inner), TypeKind::DynTrait(_))
            {
                inh_targets.push((inner, true));
            }
            for &(inh_self, require_ref_self) in &inh_targets {
                if ty_args.is_empty()
                    && let Some(fid) = self.sema.get_inherent_method(inh_self, method)
                    && self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                {
                    let want_ref_ok = !require_ref_self
                        || self.sema.fn_sigs[fid.0 as usize]
                            .self_param
                            .is_some_and(|(wr, _)| wr);
                    if want_ref_ok {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        let recv_is_concrete_non_tp_local = matches!(
                            &hrecv.kind,
                            HirExprKind::Local(lid)
                                if !self
                                    .type_param_vars
                                    .contains(&self.locals[lid.0 as usize].name)
                        );
                        let inh_self_is_tp = !recv_is_concrete_non_tp_local
                            && !self.sema.subst_stack.is_empty()
                            && (matches!(
                                &hrecv.kind,
                                HirExprKind::Local(lid)
                                    if self
                                        .type_param_vars
                                        .contains(&self.locals[lid.0 as usize].name)
                            ) || self.sema.subst_stack.iter().any(|s| {
                                s.types.iter().any(|(k, &v)| {
                                    k != "Self"
                                        && (v == inh_self
                                            || self.sema.types.deref_inner(v) == Some(inh_self))
                                })
                            }));
                        if inh_self_is_tp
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
                        if matches!(method, "as_ref" | "as_mut")
                            && args.is_empty()
                            && !self.sema.subst_stack.is_empty()
                            && let Some(exp) = expected
                            && sig.ret != exp
                            && sig.ret != TY_NEVER
                            && let TypeKind::Ref {
                                inner: exp_inner, ..
                            } = *self.sema.types.get(exp)
                            && self.sema.subst_stack.iter().any(|s| {
                                s.types.iter().any(|(k, &v)| {
                                    k != "Self"
                                        && (v == target_self
                                            || v == inh_self
                                            || self.sema.types.deref_inner(v) == Some(inh_self))
                                })
                            })
                            && let Some(ar_tid) = self.sema.core_trait_id(
                                "convert",
                                if method == "as_mut" { "AsMut" } else { "AsRef" },
                            )
                            && (self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    target_self,
                                    method,
                                    Some(ar_tid),
                                    &[exp_inner],
                                )
                                .is_some()
                                || self
                                    .sema
                                    .find_trait_impl_method_with_trait_args(
                                        inh_self,
                                        method,
                                        Some(ar_tid),
                                        &[exp_inner],
                                    )
                                    .is_some())
                        {
                            continue;
                        }
                        if inh_self_is_tp && args.len() + 1 == sig.params.len() && !args.is_empty()
                        {
                            let mut skip_for_trait = false;
                            if args.len() == 1
                                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                                && a0_ty != sig.params[1]
                                && self.sema.types.deref_inner(a0_ty) == Some(sig.params[1])
                                && self
                                    .find_ref_aware_trait_method(inh_self, method, a0_ty, false)
                                    .is_some()
                            {
                                skip_for_trait = true;
                            }
                            if !skip_for_trait {
                                for (ai, arg) in args.iter().enumerate() {
                                    let Some(aty) = self.quick_infer_expr_ty(arg) else {
                                        continue;
                                    };
                                    let pty = sig.params[ai + 1];
                                    let same_deref = self.sema.types.deref_inner(aty).is_some()
                                        && self.sema.types.deref_inner(aty)
                                            == self.sema.types.deref_inner(pty);
                                    if aty != pty
                                        && !same_deref
                                        && self.sema.types.deref_inner(aty) != Some(pty)
                                    {
                                        let trait_matches = self
                                            .sema
                                            .find_trait_impl_method(inh_self, method, None)
                                            .is_some_and(|(_, impl_subst, fdecl, _, fn_mod, _)| {
                                                fdecl.params.len() == args.len() + 1
                                                    && match fdecl.params.get(ai + 1) {
                                                        Some(FnParam::Typed {
                                                            ty: pte, ..
                                                        }) => {
                                                            self.sema.push_subst(impl_subst);
                                                            let tpty = self
                                                                .sema
                                                                .resolve_type(
                                                                    pte,
                                                                    fn_mod,
                                                                    Some(inh_self),
                                                                )
                                                                .ok();
                                                            self.sema.pop_subst();
                                                            tpty == Some(aty)
                                                        }
                                                        _ => false,
                                                    }
                                            });
                                        if trait_matches {
                                            skip_for_trait = true;
                                            break;
                                        }
                                    }
                                }
                            }
                            if skip_for_trait {
                                continue;
                            }
                        }
                        let (want_ref, want_mut) = sig.self_param.unwrap();
                        if args.len() + 1 != sig.params.len() {
                            if inh_self_is_tp
                                && let Some((_, _, fdecl, ..)) =
                                    self.sema.find_trait_impl_method(inh_self, method, None)
                                && fdecl.params.len() == args.len() + 1
                            {
                                continue;
                            }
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
                    if want_ref_ok
                        && matches!(method, "as_ref" | "as_mut")
                        && args.is_empty()
                        && !self.sema.subst_stack.is_empty()
                        && let Some(exp) = expected
                        && let TypeKind::Ref {
                            inner: exp_inner, ..
                        } = *self.sema.types.get(exp)
                        && self.sema.subst_stack.iter().any(|s| {
                            s.types.iter().any(|(k, &v)| {
                                k != "Self"
                                    && (v == target_self
                                        || v == inh_self
                                        || self.sema.types.deref_inner(v) == Some(inh_self))
                            })
                        })
                        && fdecl.ret.as_ref().is_none_or(|ret_te| {
                            self.try_resolve_under(
                                ret_te,
                                imp_mod,
                                Some(inh_self),
                                Some(&impl_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            ) != Some(exp)
                        })
                        && let Some(ar_tid) = self.sema.core_trait_id(
                            "convert",
                            if method == "as_mut" { "AsMut" } else { "AsRef" },
                        )
                        && (self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                target_self,
                                method,
                                Some(ar_tid),
                                &[exp_inner],
                            )
                            .is_some()
                            || self
                                .sema
                                .find_trait_impl_method_with_trait_args(
                                    inh_self,
                                    method,
                                    Some(ar_tid),
                                    &[exp_inner],
                                )
                                .is_some())
                    {
                        continue;
                    }
                    if want_ref_ok && fdecl.params.len() != args.len() + 1 && {
                        let mut has_matching_trait = false;
                        let mut probe = hrecv.ty;
                        for _ in 0..4 {
                            if self
                                .sema
                                .find_trait_impl_method(probe, method, None)
                                .is_some_and(|(_, _, tfdecl, ..)| {
                                    tfdecl.params.len() == args.len() + 1
                                })
                                || (!args.is_empty()
                                    && self.quick_infer_expr_ty(&args[0]).is_some_and(|a0| {
                                        self.sema
                                            .find_trait_impl_method_with_trait_args(
                                                probe,
                                                method,
                                                None,
                                                &[a0],
                                            )
                                            .is_some_and(|(_, _, tfdecl, ..)| {
                                                tfdecl.params.len() == args.len() + 1
                                            })
                                    }))
                            {
                                has_matching_trait = true;
                                break;
                            }
                            if let Some(inner) = self.sema.types.deref_inner(probe) {
                                probe = inner;
                            } else {
                                break;
                            }
                        }
                        if !has_matching_trait && probe != inh_self {
                            has_matching_trait = self
                                .sema
                                .find_trait_impl_method(inh_self, method, None)
                                .is_some_and(|(_, _, tfdecl, ..)| {
                                    tfdecl.params.len() == args.len() + 1
                                });
                        }
                        has_matching_trait
                    } {
                        continue;
                    }
                    let inh_expects_fn_mismatch = want_ref_ok
                        && !args.is_empty()
                        && fdecl.params.len() == args.len() + 1
                        && fdecl.params.iter().skip(1).zip(args.iter()).any(|(p, a)| {
                            let FnParam::Typed { ty: pte, .. } = p else {
                                return false;
                            };
                            let expects_fn = match &pte.kind {
                                TypeExprKind::ImplFn(_) => true,
                                TypeExprKind::Path { segs, args: pa }
                                    if segs.len() == 1 && pa.is_empty() =>
                                {
                                    fdecl.generics.iter().any(|gp| {
                                        matches!(
                                            gp,
                                            GenericParam::Type { name, fn_bound: Some(_), .. }
                                                if name == &segs[0]
                                        )
                                    })
                                }
                                _ => false,
                            };
                            if !expects_fn || super::ast_util::expr_is_closure_like(a) {
                                return false;
                            }
                            let Some(aty) = self.quick_infer_expr_ty(a) else {
                                return false;
                            };
                            let inner = self.sema.types.deref_inner(aty).unwrap_or(aty);
                            !matches!(
                                self.sema.types.get(inner),
                                TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                            ) && !self.sema.closures.contains_key(&inner)
                                && self.sema.core_trait_id("ops", "FnOnce").is_none_or(|ftid| {
                                    self.sema
                                        .find_trait_impl_method(inner, "call_once", Some(ftid))
                                        .is_none()
                                })
                        })
                        && self
                            .sema
                            .find_trait_impl_method(inh_self, method, None)
                            .is_some();
                    if want_ref_ok && !inh_expects_fn_mismatch {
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

            // Arbitrary `self: Pin<&mut Self>` / `self: Pin<&Self>` / `self: Arc<Self>` /
            // `self: Rc<Self>` / `self: Box<Self>` / `self: &Arc<Self>` inherent or trait methods
            // (e.g. `pin-project-lite`'s `project`, `Future::poll`, `Semaphore::acquire_many_owned`).
            let arb_self_inner: Option<TypeId> = {
                let base_ty = self
                    .sema
                    .types
                    .deref_inner(target_self)
                    .unwrap_or(target_self);
                if let TypeKind::Struct(pin_st) = self.sema.types.get(base_ty).clone()
                    && pin_st.name.starts_with("Pin<")
                    && pin_st.fields.len() == 1
                {
                    self.sema.types.deref_inner(pin_st.fields[0].ty)
                } else if let Some(bi) = self.sema.box_inner_ty(base_ty) {
                    Some(bi)
                } else if let Some(ri) = self.sema.rc_inner_ty(base_ty) {
                    Some(ri)
                } else if let Some((gid, margs)) = self.sema.mono_type_origin.get(&base_ty)
                    && self.sema.generic_types[gid.0 as usize].name == "Arc"
                    && let Some(MonoArg::Type(ai)) = margs.first()
                {
                    Some(*ai)
                } else if !matches!(
                    self.sema.types.get(base_ty),
                    TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                ) {
                    self.sema
                        .core_trait_id("ops", "Deref")
                        .and_then(|dtid| {
                            self.sema.resolve_assoc_type(base_ty, Some(dtid), "Target")
                        })
                        .filter(|&dt| dt != base_ty && !self.sema.types.is_unsized(dt))
                } else {
                    None
                }
            };
            if let Some(pin_inner) = arb_self_inner {
                if ty_args.is_empty()
                    && let Some(fid) =
                        self.sema
                            .get_inherent_method(pin_inner, method)
                            .or_else(|| {
                                let ftid = self.sema.core_future_trait_id()?;
                                self.sema
                                    .local_trait_impl_methods
                                    .get(&crate::rust::sema::LocalTraitMethodRef(
                                        pin_inner, ftid, method,
                                    ))
                                    .copied()
                            })
                {
                    self.sema.ensure_rpit_fn_checked(fid)?;
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    let self_matches = sig.self_param.is_none()
                        && sig.params.len() == args.len() + 1
                        && (sig.params[0] == target_self
                            || self.sema.types.deref_inner(sig.params[0]) == Some(target_self)
                            || self.sema.types.deref_inner(target_self) == Some(sig.params[0]));
                    if self_matches {
                        let self_arg = if sig.params[0] == target_self {
                            hrecv
                        } else if let TypeKind::Ref { mutable, inner } =
                            self.sema.types.get(sig.params[0]).clone()
                            && inner == target_self
                        {
                            self.make_ref_expr(hrecv, mutable, sig.params[0], recv_span)
                        } else {
                            self.coerce_expr(hrecv, sig.params[0])?
                        };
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
                    self.sema.find_generic_impl_method(pin_inner, method)
                    && matches!(
                        fdecl.params.first(),
                        Some(FnParam::Typed { pat: Pat { kind: PatKind::Ident { name, .. }, .. }, .. })
                            if name == "self"
                    )
                {
                    let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                    let self_arg = if let Some(FnParam::Typed { ty, .. }) = fdecl.params.first()
                        && let TypeExprKind::Ref { mutable, .. } = &ty.kind
                        && !matches!(self.sema.types.get(hrecv.ty), TypeKind::Ref { .. })
                    {
                        let rty = self.sema.types.intern_ref(*mutable, hrecv.ty);
                        self.make_ref_expr(hrecv, *mutable, rty, recv_span)
                    } else {
                        hrecv
                    };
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
                        Some((self_arg, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                    .sema
                    .find_trait_impl_method_ex(pin_inner, method, None, &[], false)
                    && matches!(
                        fdecl.params.first(),
                        Some(FnParam::Typed { pat: Pat { kind: PatKind::Ident { name, .. }, .. }, .. })
                            if name == "self"
                    )
                {
                    let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                    let self_arg = if let Some(FnParam::Typed { ty, .. }) = fdecl.params.first()
                        && let TypeExprKind::Ref { mutable, .. } = &ty.kind
                        && !matches!(self.sema.types.get(hrecv.ty), TypeKind::Ref { .. })
                    {
                        let rty = self.sema.types.intern_ref(*mutable, hrecv.ty);
                        self.make_ref_expr(hrecv, *mutable, rty, recv_span)
                    } else {
                        hrecv
                    };
                    return self.call_generic_fn_or_method(
                        MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: String::from(method),
                        },
                        fn_mod,
                        fn_file,
                        Some(pin_inner),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        Some((self_arg, recv_span)),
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
                if let Some(fid) = self.sema.get_inherent_method(dyn_ty, method) {
                    self.sema.ensure_rpit_fn_checked(fid)?;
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
                    let dyn_self_recv = if let TypeKind::Ptr { mutable, inner } =
                        *self.sema.types.get(dyn_recv.ty)
                        && inner == dyn_ty
                    {
                        let rspan = dyn_recv.span;
                        let ref_ty = self.sema.types.intern_ref(mutable, dyn_ty);
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(dyn_recv),
                            },
                            ty: ref_ty,
                            span: rspan,
                        }
                    } else {
                        dyn_recv
                    };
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
                        Some((dyn_self_recv, recv_span)),
                        args,
                        expected,
                        span,
                    );
                }
                if let Some(res) = self
                    .try_emit_dyn_method_call(&hrecv, dyn_recv, dyn_ty, None, method, args, span)?
                {
                    return Ok(res);
                }
            }

            let recv_var_name_for_clone: Option<String> = match &hrecv.kind {
                HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.clone()),
                HirExprKind::Field { field_idx, .. } => self.captured_env.as_ref().and_then(|ce| {
                    ce.vars
                        .iter()
                        .find(|(_, cv)| cv.field_idx == *field_idx)
                        .map(|(n, _)| n.clone())
                }),
                HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner,
                } => match &inner.kind {
                    HirExprKind::Field { field_idx, .. } => {
                        self.captured_env.as_ref().and_then(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .map(|(n, _)| n.clone())
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            let clone_tid_opt = (method == "clone")
                .then(|| self.sema.core_trait_id("clone", "Clone"))
                .flatten();
            let recv_tp_has_clone = clone_tid_opt.is_some_and(|ctid| {
                recv_var_name_for_clone
                    .as_ref()
                    .is_some_and(|vn| self.type_param_vars.contains(vn))
                    && self
                        .ty_trait_bound_hints
                        .get(&target_self)
                        .is_some_and(|hs| hs.iter().any(|(t, _)| *t == ctid))
            });
            let prefer_ref_clone = method == "clone"
                && matches!(
                    self.sema.types.get(target_self),
                    TypeKind::Ref { mutable: false, inner }
                        if expected == Some(target_self)
                            || (recv_tp_has_clone && expected != Some(*inner))
                );
            if method == "clone"
                && args.is_empty()
                && ty_args.is_empty()
                && !prefer_ref_clone
                && self
                    .sema
                    .opaque_alias_underlying
                    .contains_key(&stripped_recv.ty)
                && !self.sema.type_needs_drop(stripped_recv.ty)
            {
                return Ok(self.materialize_copy_clone(stripped_recv, span));
            }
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
                if recv_mut
                    && (method == "clone" || (method == "to_owned" && expected != Some(inner)))
                    && let TypeKind::Ref {
                        mutable: false,
                        inner: inner2,
                    } = *self.sema.types.get(inner)
                    && !matches!(self.sema.types.get(inner2), TypeKind::DynTrait(_))
                {
                    trait_probes.push((inner2, Some(true)));
                }
                let inner_has_inherent = !skip_inherent_for_type_param
                    && !prefer_ref_trait_over_prim
                    && (self
                        .sema
                        .get_inherent_method(inner, method)
                        .is_some_and(|fid| {
                            matches!(
                                self.sema.fn_sigs[fid.0 as usize].self_param,
                                Some((is_ref, is_mut)) if !(is_ref && is_mut && !recv_mut)
                            )
                        })
                        || self
                            .sema
                            .find_generic_impl_method(inner, method)
                            .is_some_and(|(_, _, fdecl, _, _, _)| {
                                fdecl.params.len() == args.len() + 1
                                    && matches!(
                                        fdecl.params.first(),
                                        Some(FnParam::SelfParam { is_ref, is_mut, .. })
                                            if !(*is_ref && *is_mut && !recv_mut)
                                    )
                            }));
                if !inner_has_inherent && !(method == "clone" && self.sema.types.is_unsized(inner))
                {
                    trait_probes.push((inner, Some(true)));
                }
                if recv_mut && self.sema.types.is_unsized(inner) {
                    let imm_ref = self.sema.types.intern_ref(false, inner);
                    trait_probes.push((imm_ref, Some(true)));
                }
                if let TypeKind::Array { elem, .. } = self.sema.types.get(inner).clone() {
                    let sl = self.sema.types.intern_slice(elem);
                    trait_probes.push((sl, Some(true)));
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
                if let TypeKind::Array { elem, .. } = self.sema.types.get(target_self).clone() {
                    let sl = self.sema.types.intern_slice(elem);
                    trait_probes.push((sl, Some(true)));
                    let imm_sl_ref = self.sema.types.intern_ref(false, sl);
                    let mut_sl_ref = self.sema.types.intern_ref(true, sl);
                    trait_probes.push((imm_sl_ref, Some(false)));
                    trait_probes.push((mut_sl_ref, Some(false)));
                }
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
            let (is_direct_param_bound, recv_is_concrete_local, param_bound_hints): (
                bool,
                bool,
                Vec<(TraitId, Vec<TypeId>)>,
            ) = {
                let recv_var_name: Option<String> = match &hrecv.kind {
                    HirExprKind::Local(lid) => Some(self.locals[lid.0 as usize].name.clone()),
                    HirExprKind::Field { field_idx, .. } => {
                        self.captured_env.as_ref().and_then(|ce| {
                            ce.vars
                                .iter()
                                .find(|(_, cv)| cv.field_idx == *field_idx)
                                .map(|(n, _)| n.clone())
                        })
                    }
                    HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } => match &inner.kind {
                        HirExprKind::Field { field_idx, .. } => {
                            self.captured_env.as_ref().and_then(|ce| {
                                ce.vars
                                    .iter()
                                    .find(|(_, cv)| cv.field_idx == *field_idx)
                                    .map(|(n, _)| n.clone())
                            })
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let is_direct_param_bound = recv_var_name
                    .as_ref()
                    .is_some_and(|vn| self.param_trait_bound_hints.contains_key(vn));
                let recv_is_concrete_local = recv_var_name
                    .as_ref()
                    .is_some_and(|vn| !self.type_param_vars.contains(vn));
                let mut hints = if let Some(ref vname) = recv_var_name {
                    self.param_trait_bound_hints
                        .get(vname)
                        .cloned()
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if hints.is_empty()
                    && let HirExprKind::CallDirect { callee, .. } = &hrecv.kind
                    && let Some((owner_ty, owner_tids, ret_tids)) =
                        self.sema.fn_ret_assoc_bounds.get(callee)
                    && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                        btids.iter().any(|bt| owner_tids.contains(bt))
                            && self
                                .sema
                                .subst_stack
                                .iter()
                                .rev()
                                .any(|s| s.types.get(gname) == Some(owner_ty))
                    })
                {
                    hints.extend(ret_tids.iter().map(|&tid| (tid, Vec::new())));
                }
                if hints.is_empty()
                    && let HirExprKind::Field {
                        base, field_idx, ..
                    } = &hrecv.kind
                {
                    let mut bcur = base.ty;
                    while let Some(inner) = self.sema.types.deref_inner(bcur) {
                        bcur = inner;
                    }
                    if let Some(bgid) = self.sema.mono_type_origin.get(&bcur).map(|(g, _)| *g) {
                        let tpl = self.sema.generic_types[bgid.0 as usize].clone();
                        let field_te_opt = match &tpl.kind {
                            GenericTypeKind::Struct(sd) => match &sd.kind {
                                StructKind::Named(fs) => fs.get(*field_idx).map(|f| f.ty.clone()),
                                StructKind::Tuple(fs) => fs.get(*field_idx).map(|f| f.ty.clone()),
                                StructKind::Unit => None,
                            },
                            _ => None,
                        };
                        if let Some(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: fa },
                            ..
                        }) = field_te_opt
                            && fa.is_empty()
                            && segs.len() == 2
                            && let Some(GenericParam::Type { trait_bounds, .. }) =
                                tpl.generics.iter().find(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                                })
                        {
                            let aname = &segs[1];
                            let mut seen = Vec::new();
                            for bp in trait_bounds {
                                if let Some(tid) = self.sema.resolve_trait_path(bp, tpl.mod_id) {
                                    for stid in self.sema.collect_supertraits(tid) {
                                        let tr = self.sema.traits[stid.0 as usize].clone();
                                        for it in &tr.decl.items {
                                            if let TraitItem::Type {
                                                name: tname,
                                                trait_bound_args,
                                                ..
                                            } = it
                                                && tname == aname
                                            {
                                                for (abp, _) in trait_bound_args {
                                                    if let Some(ab_tid) = self
                                                        .sema
                                                        .resolve_trait_path(abp, tr.mod_id)
                                                    {
                                                        for sup in
                                                            self.sema.collect_supertraits(ab_tid)
                                                        {
                                                            if !seen.contains(&sup) {
                                                                seen.push(sup);
                                                                hints.push((sup, Vec::new()));
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if hints.is_empty() {
                    if let Some(v) = self.ty_trait_bound_hints.get(&target_self) {
                        hints.extend(v.iter().cloned());
                    }
                    let mut cur = target_self;
                    while let Some(inner) = self.sema.types.deref_inner(cur) {
                        if let Some(v) = self.ty_trait_bound_hints.get(&inner) {
                            hints.extend(v.iter().cloned());
                        }
                        cur = inner;
                    }
                } else {
                    let mut extra: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                    let mut extra_append: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                    let mut cur_opt = Some(target_self);
                    while let Some(cur) = cur_opt {
                        if let Some(v) = self.ty_trait_bound_hints.get(&cur) {
                            for h in v {
                                if !h.1.is_empty()
                                    && hints.iter().any(|(t, a)| *t == h.0 && a.is_empty())
                                {
                                    if !hints.contains(h) && !extra.contains(h) {
                                        extra.push(h.clone());
                                    }
                                } else if !recv_is_concrete_local
                                    && cur == target_self
                                    && !hints.iter().any(|(t, _)| *t == h.0)
                                    && !extra.contains(h)
                                    && !extra_append.contains(h)
                                {
                                    extra_append.push(h.clone());
                                }
                            }
                        }
                        cur_opt = self.sema.types.deref_inner(cur);
                    }
                    if !extra.is_empty() {
                        extra.extend(hints);
                        hints = extra;
                    }
                    if !extra_append.is_empty() {
                        hints.extend(extra_append);
                    }
                }
                (is_direct_param_bound, recv_is_concrete_local, hints)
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
                        self.sema.get_inherent_method(si, method).is_some()
                            || self.sema.find_generic_impl_method(si, method).is_some()
                    })
                };
            for (probe_idx, &(tr_self, want_ref_opt)) in trait_probes.iter().enumerate() {
                if !is_direct_param_bound
                    && recv_is_concrete_local
                    && matches!(
                        method,
                        "len"
                            | "is_empty"
                            | "first"
                            | "last"
                            | "split_first"
                            | "split_last"
                            | "as_ptr"
                            | "as_mut_ptr"
                    )
                    && matches!(
                        self.sema.types.get(tr_self),
                        TypeKind::Ref { inner, .. }
                            if matches!(self.sema.types.get(*inner), TypeKind::Slice(_))
                    )
                {
                    continue;
                }
                let mut found_tr = None;
                for (btid, bargs) in &param_bound_hints {
                    if method == "extend"
                        && args.len() == 1
                        && bargs.len() == 1
                        && Some(*btid) == self.sema.core_trait_id("iter", "Extend")
                        && let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                        && let Some(item_ty) =
                            self.sema.resolve_assoc_type(aty, Some(ii_tid), "Item")
                        && item_ty != bargs[0]
                    {
                        continue;
                    }
                    let tdecl = &self.sema.traits[btid.0 as usize].decl;
                    if let Some(TraitItem::Fn(tf)) = tdecl.items.iter().find(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(f)
                                if f.name == method && f.params.len() == args.len() + 1
                        )
                    }) {
                        enum RetArg0Kind {
                            Direct,
                            Ref,
                            WrapperArg0,
                        }
                        let ret_matches_arg0 = |ret_opt: Option<&TypeExpr>, g0: &str| {
                            let rt = ret_opt?;
                            match &rt.kind {
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && segs[0] == g0 =>
                                {
                                    Some(RetArg0Kind::Direct)
                                }
                                TypeExprKind::Ref { inner, .. }
                                    if matches!(
                                        &inner.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty() && segs[0] == g0
                                    ) =>
                                {
                                    Some(RetArg0Kind::Ref)
                                }
                                TypeExprKind::Path { args, .. }
                                    if matches!(
                                        args.first(),
                                        Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Path { segs, args: ia },
                                            ..
                                        })) if segs.len() == 1 && ia.is_empty() && segs[0] == g0
                                    ) =>
                                {
                                    Some(RetArg0Kind::WrapperArg0)
                                }
                                _ => None,
                            }
                        };
                        let ret_arg0_kind = if bargs.len() <= 1
                            && let Some(GenericParam::Type { name: g0, .. }) =
                                tdecl.generics.first()
                        {
                            ret_matches_arg0(tf.ret.as_ref(), g0)
                        } else {
                            None
                        };
                        let p1_is_ref_opt = if bargs.len() == 1
                            && args.len() == 1
                            && let Some(GenericParam::Type { name: g0, .. }) =
                                tdecl.generics.first()
                            && let Some(FnParam::Typed { ty: p1_te, .. }) = tf.params.get(1)
                        {
                            match &p1_te.kind {
                                TypeExprKind::Path { segs, args: pa }
                                    if segs.len() == 1 && pa.is_empty() && segs[0] == *g0 =>
                                {
                                    Some(false)
                                }
                                TypeExprKind::Ref { inner, .. }
                                    if matches!(
                                        &inner.kind,
                                        TypeExprKind::Path { segs, args: pa }
                                            if segs.len() == 1 && pa.is_empty() && segs[0] == *g0
                                    ) =>
                                {
                                    Some(true)
                                }
                                _ => None,
                            }
                        } else {
                            None
                        };
                        if ret_arg0_kind.is_none()
                            && bargs.len() >= 2
                            && let Some(exp) = expected
                            && let Some(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                    },
                                ..
                            }) = &tf.ret
                            && rsegs.len() == 1
                            && rargs.is_empty()
                            && let Some(ret_gp_idx) = tdecl.generics.iter().position(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &rsegs[0])
                            })
                            && let Some(&hint_ret_ty) = bargs.get(ret_gp_idx)
                            && hint_ret_ty != exp
                        {
                            let mut exp_bargs = bargs.clone();
                            exp_bargs[ret_gp_idx] = exp;
                            if let Some(exp_tr) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(*btid),
                                &exp_bargs,
                                true,
                            ) {
                                found_tr = Some(exp_tr);
                                break;
                            }
                            continue;
                        }
                        if let Some(kind) = ret_arg0_kind
                            && let Some(exp) = expected
                        {
                            let exp_arg = match kind {
                                RetArg0Kind::Direct => Some(exp),
                                RetArg0Kind::Ref => self.sema.types.deref_inner(exp),
                                RetArg0Kind::WrapperArg0 => {
                                    self.sema.mono_type_origin.get(&exp).and_then(|(_, margs)| {
                                        match margs.first() {
                                            Some(MonoArg::Type(t)) => Some(*t),
                                            _ => None,
                                        }
                                    })
                                }
                            };
                            if let Some(ea) = exp_arg
                                && bargs.first() != Some(&ea)
                                && (bargs.is_empty()
                                    || !is_direct_param_bound
                                    || matches!(kind, RetArg0Kind::Direct)
                                    || param_bound_hints
                                        .iter()
                                        .any(|(tid, ba)| tid == btid && ba.as_slice() == [ea]))
                            {
                                if let Some(exp_tr) = self.sema.find_trait_impl_method_ex(
                                    tr_self,
                                    method,
                                    Some(*btid),
                                    &[ea],
                                    true,
                                ) {
                                    found_tr = Some(exp_tr);
                                    break;
                                }
                                if matches!(kind, RetArg0Kind::WrapperArg0) {
                                    continue;
                                }
                            }
                        }
                        if method == "try_into"
                            && bargs.len() == 1
                            && let Some(exp) = expected
                            && let TypeKind::Enum(et) = self.sema.types.get(exp).clone()
                            && let Some(ok_v) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            && bargs[0] != ok_v.fields[0].ty
                        {
                            continue;
                        }
                        if let Some(p1_is_ref) = p1_is_ref_opt
                            && let Some(raw_aty) = self.quick_infer_expr_ty(&args[0])
                        {
                            let eff_aty = if p1_is_ref {
                                self.sema.types.deref_inner(raw_aty).unwrap_or(raw_aty)
                            } else {
                                raw_aty
                            };
                            if eff_aty != bargs[0] {
                                if let Some(arg_tr) = self.sema.find_trait_impl_method_ex(
                                    tr_self,
                                    method,
                                    Some(*btid),
                                    &[eff_aty],
                                    true,
                                ) {
                                    found_tr = Some(arg_tr);
                                    break;
                                }
                                continue;
                            }
                        }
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
                    && !param_bound_hints.is_empty()
                    && trait_probes[probe_idx + 1..]
                        .iter()
                        .any(|&(later_self, _)| {
                            param_bound_hints.iter().any(|(btid, bargs)| {
                                self.sema
                                    .find_trait_impl_method_ex(
                                        later_self,
                                        method,
                                        Some(*btid),
                                        bargs,
                                        true,
                                    )
                                    .is_some()
                            })
                        })
                {
                    continue;
                }
                if found_tr.is_none()
                    && matches!(method, "borrow" | "borrow_mut")
                    && args.is_empty()
                    && let Some(exp) = expected
                    && let Some(exp_inner) = self.sema.types.deref_inner(exp)
                    && let Some(btid) = self.sema.core_trait_id(
                        "borrow",
                        if method == "borrow_mut" {
                            "BorrowMut"
                        } else {
                            "Borrow"
                        },
                    )
                {
                    found_tr = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        Some(btid),
                        &[exp_inner],
                        true,
                    );
                }
                if found_tr.is_none()
                    && method == "extend"
                    && args.len() == 1
                    && let Some(ext_tid) = self.sema.core_trait_id("iter", "Extend")
                {
                    let slice_ref_hint = self
                        .sema
                        .vec_elem_ty(tr_self)
                        .filter(|&et| {
                            self.sema.types.is_numeric(et)
                                && super::ast_util::expr_has_untyped_num_lit(&args[0])
                        })
                        .and_then(|et| {
                            let is_ref_slice_expr = |e: &Expr| {
                                matches!(
                                    &e.kind,
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        expr: sub,
                                    } if matches!(
                                        &sub.kind,
                                        ExprKind::Array(_)
                                            | ExprKind::ArrayRepeat { .. }
                                            | ExprKind::Index { .. }
                                    )
                                )
                            };
                            let looks_slice_ref = is_ref_slice_expr(&args[0])
                                || matches!(
                                    &args[0].kind,
                                    ExprKind::Match { arms, .. }
                                        if arms.iter().any(|a| is_ref_slice_expr(&a.body))
                                );
                            looks_slice_ref.then(|| {
                                let sl = self.sema.types.intern_slice(et);
                                self.sema.types.intern_ref(false, sl)
                            })
                        });
                    let ii_tid = self.sema.core_trait_id("iter", "IntoIterator");
                    let resolve_item = |this: &mut Self, aty: TypeId| {
                        ii_tid.and_then(|tid| this.sema.resolve_assoc_type(aty, Some(tid), "Item"))
                    };
                    let item_ty_opt = slice_ref_hint
                        .and_then(|sh| self.check_expr(&args[0], Some(sh)).ok().map(|h| h.ty))
                        .and_then(|t| resolve_item(self, t))
                        .or_else(|| {
                            self.quick_infer_expr_ty(&args[0])
                                .and_then(|t| resolve_item(self, t))
                        })
                        .or_else(|| {
                            self.check_expr(&args[0], None)
                                .ok()
                                .map(|h| h.ty)
                                .and_then(|t| resolve_item(self, t))
                        })
                        .or_else(|| {
                            self.sema
                                .vec_elem_ty(tr_self)
                                .and_then(|et| {
                                    self.check_iter_expr_with_item_hint(&args[0], et)
                                        .ok()
                                        .map(|h| h.ty)
                                })
                                .and_then(|t| resolve_item(self, t))
                        });
                    if let Some(item_ty) = item_ty_opt {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ext_tid),
                            &[item_ty],
                            true,
                        );
                    }
                    if found_tr.is_none()
                        && let Some(et) = self.sema.vec_elem_ty(tr_self)
                    {
                        if let Ok(h_hinted) = self.check_iter_expr_with_item_hint(&args[0], et)
                            && let Some(hint_item) = resolve_item(self, h_hinted.ty)
                        {
                            found_tr = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(ext_tid),
                                &[hint_item],
                                true,
                            );
                        }
                        if found_tr.is_none() && item_ty_opt.is_none() {
                            found_tr = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(ext_tid),
                                &[et],
                                true,
                            );
                        }
                    }
                }
                if found_tr.is_none()
                    && param_bound_hints.is_empty()
                    && matches!(
                        method,
                        "len"
                            | "is_empty"
                            | "first"
                            | "last"
                            | "split_first"
                            | "split_last"
                            | "as_ptr"
                            | "as_mut_ptr"
                    )
                    && matches!(
                        self.sema.types.get(tr_self),
                        TypeKind::Ref { inner, .. }
                            if matches!(self.sema.types.get(*inner), TypeKind::Slice(_))
                    )
                {
                    continue;
                }
                if found_tr.is_none()
                    && param_bound_hints.is_empty()
                    && matches!(
                        method,
                        "get"
                            | "get_mut"
                            | "iter"
                            | "iter_mut"
                            | "first"
                            | "last"
                            | "len"
                            | "is_empty"
                            | "split_first"
                            | "split_last"
                            | "as_ptr"
                            | "as_mut_ptr"
                    )
                    && !matches!(
                        self.sema
                            .types
                            .get(self.sema.types.deref_inner(tr_self).unwrap_or(tr_self)),
                        TypeKind::Slice(_)
                    )
                {
                    let deref_tid = self.sema.core_trait_id("ops", "Deref");
                    let mut dcur = tr_self;
                    let mut deref_to_slice = false;
                    for _ in 0..4 {
                        let next_ty = self
                            .sema
                            .types
                            .deref_inner(dcur)
                            .or_else(|| self.sema.box_inner_ty(dcur))
                            .or_else(|| self.sema.rc_inner_ty(dcur))
                            .or_else(|| {
                                deref_tid.and_then(|dtid| {
                                    self.sema.resolve_assoc_type(dcur, Some(dtid), "Target")
                                })
                            });
                        let Some(nt) = next_ty else {
                            break;
                        };
                        if nt == dcur {
                            break;
                        }
                        dcur = nt;
                        if matches!(self.sema.types.get(dcur), TypeKind::Slice(_)) {
                            deref_to_slice = true;
                            break;
                        }
                    }
                    if deref_to_slice {
                        continue;
                    }
                }
                let mut local_generic_tids: Vec<TraitId> = Vec::new();
                if found_tr.is_none() {
                    let mut local_tids: Vec<TraitId> = Vec::new();
                    for &tid in self.sema.modules[self.mod_id].traits.values() {
                        let tr = &self.sema.traits[tid.0 as usize];
                        if tr.decl.items.iter().any(|it| {
                            matches!(
                                it,
                                TraitItem::Fn(f)
                                    if f.name == method && f.generics.len() >= ty_args.len()
                            )
                        }) {
                            if tr.decl.generics.is_empty() {
                                if !local_tids.contains(&tid) {
                                    local_tids.push(tid);
                                }
                            } else if !local_generic_tids.contains(&tid) {
                                local_generic_tids.push(tid);
                            }
                        }
                    }
                    let has_local_generic = !local_generic_tids.is_empty();
                    local_tids.sort_unstable();
                    local_generic_tids.sort_unstable();
                    if local_tids.is_empty()
                        && !has_local_generic
                        && !(matches!(method, "as_ref" | "as_mut")
                            && self.sema.box_inner_ty(tr_self).is_some())
                    {
                        let deref_tid = self.sema.core_trait_id("ops", "Deref");
                        let mut dcur = tr_self;
                        let mut deref_has_inherent = false;
                        for _ in 0..4 {
                            let next_ty = self
                                .sema
                                .types
                                .deref_inner(dcur)
                                .or_else(|| self.sema.box_inner_ty(dcur))
                                .or_else(|| self.sema.rc_inner_ty(dcur))
                                .or_else(|| {
                                    deref_tid.and_then(|dtid| {
                                        self.sema.resolve_assoc_type(dcur, Some(dtid), "Target")
                                    })
                                });
                            let Some(nt) = next_ty else {
                                break;
                            };
                            if nt == dcur {
                                break;
                            }
                            dcur = nt;
                            if self
                                .sema
                                .get_inherent_method(dcur, method)
                                .is_some_and(|fid| {
                                    self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                                })
                                || self
                                    .sema
                                    .find_generic_impl_method(dcur, method)
                                    .is_some_and(|(_, _, fd, ..)| {
                                        matches!(fd.params.first(), Some(FnParam::SelfParam { .. }))
                                    })
                            {
                                deref_has_inherent = true;
                                break;
                            }
                        }
                        if deref_has_inherent {
                            continue;
                        }
                    }
                    if !local_tids.is_empty() && !has_local_generic {
                        let mut matches_found = Vec::new();
                        for &tid in &local_tids {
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
                        if matches_found.is_empty() {
                            let later_probe_has_local =
                                trait_probes[probe_idx + 1..]
                                    .iter()
                                    .any(|&(later_self, _)| {
                                        local_tids.iter().any(|&tid| {
                                            self.sema
                                                .find_trait_impl_method_ex(
                                                    later_self,
                                                    method,
                                                    Some(tid),
                                                    &[],
                                                    true,
                                                )
                                                .is_some()
                                        })
                                    });
                            let mut deref_has_local = false;
                            if !later_probe_has_local {
                                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                                let mut dcur = tr_self;
                                for _ in 0..4 {
                                    let next_ty = self
                                        .sema
                                        .types
                                        .deref_inner(dcur)
                                        .or_else(|| self.sema.box_inner_ty(dcur))
                                        .or_else(|| self.sema.rc_inner_ty(dcur))
                                        .or_else(|| {
                                            deref_tid.and_then(|dtid| {
                                                self.sema.resolve_assoc_type(
                                                    dcur,
                                                    Some(dtid),
                                                    "Target",
                                                )
                                            })
                                        });
                                    let Some(nt) = next_ty else {
                                        break;
                                    };
                                    if nt == dcur {
                                        break;
                                    }
                                    dcur = nt;
                                    if local_tids.iter().any(|&tid| {
                                        self.sema
                                            .find_trait_impl_method_ex(
                                                dcur,
                                                method,
                                                Some(tid),
                                                &[],
                                                true,
                                            )
                                            .is_some()
                                    }) || self
                                        .sema
                                        .get_inherent_method(dcur, method)
                                        .is_some_and(|fid| {
                                            self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                                        })
                                        || self
                                            .sema
                                            .find_generic_impl_method(dcur, method)
                                            .is_some_and(|(_, _, fd, ..)| {
                                                matches!(
                                                    fd.params.first(),
                                                    Some(FnParam::SelfParam { .. })
                                                )
                                            })
                                    {
                                        deref_has_local = true;
                                        break;
                                    }
                                }
                            }
                            if later_probe_has_local || deref_has_local {
                                continue;
                            }
                        }
                        if !ty_args.is_empty() {
                            matches_found.retain(|m| m.2.generics.len() >= ty_args.len());
                        }
                        if matches_found.len() == 1 {
                            if matches_found[0].2.params.len() == args.len() + 1 {
                                found_tr = matches_found.into_iter().next();
                            }
                        } else if matches_found.len() > 1 {
                            let arity_ok: Vec<_> = matches_found
                                .iter()
                                .filter(|m| m.2.params.len() == args.len() + 1)
                                .cloned()
                                .collect();
                            if !arity_ok.is_empty() {
                                matches_found = arity_ok;
                            }
                            if matches_found.len() == 1 {
                                found_tr = matches_found.first().cloned();
                            }
                            if found_tr.is_none()
                                && let Some(exp_ty) = expected
                            {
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
                            if found_tr.is_none()
                                && let Some(itid) = self.impl_trait_id
                            {
                                let it_mod = self.sema.traits[itid.0 as usize].mod_id;
                                let assoc_bound_tids: Vec<TraitId> = self.sema.traits
                                    [itid.0 as usize]
                                    .decl
                                    .items
                                    .iter()
                                    .filter_map(|it| match it {
                                        TraitItem::Type {
                                            trait_bound_args, ..
                                        } => Some(trait_bound_args.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                                    .filter_map(|(bp, _)| self.sema.resolve_trait_path(&bp, it_mod))
                                    .collect();
                                if !assoc_bound_tids.is_empty() {
                                    found_tr = matches_found
                                        .iter()
                                        .find(|(imp_idx, _, _, _, _, _)| {
                                            self.sema.trait_impls[*imp_idx]
                                                .trait_id
                                                .is_some_and(|tid| assoc_bound_tids.contains(&tid))
                                        })
                                        .cloned();
                                }
                            }
                            if found_tr.is_none() {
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
                }
                if found_tr.is_none()
                    && !local_generic_tids.is_empty()
                    && args.len() == 1
                    && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
                {
                    let a0_deref = self.sema.types.deref_inner(a0_ty);
                    'local_arg: for &ltid in &local_generic_tids {
                        for cand_arg in [Some(a0_ty), a0_deref].into_iter().flatten() {
                            if let Some(m) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(ltid),
                                &[cand_arg],
                                true,
                            ) {
                                found_tr = Some(m);
                                break 'local_arg;
                            }
                        }
                    }
                }
                let exp_ty_unbound_arg0 =
                    |sema: &crate::rust::sema::Sema, fidx: usize, fdecl: &FnDecl| -> bool {
                        let imp = &sema.trait_impls[fidx];
                        let Some(GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: pa },
                            ..
                        })) = imp
                            .block
                            .trait_path
                            .as_ref()
                            .and_then(|(_, targs)| targs.first())
                        else {
                            return false;
                        };
                        if segs.len() != 1
                        || !pa.is_empty()
                        || !imp.block.generics.iter().any(|gp| {
                            matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                        })
                    {
                        return false;
                    }
                        let pname = &segs[0];
                        if super::ast_util::type_expr_mentions_ident(&imp.block.target, pname) {
                            return false;
                        }
                        if fdecl
                            .ret
                            .as_ref()
                            .is_some_and(|rt| super::ast_util::type_expr_mentions_ident(rt, pname))
                        {
                            return false;
                        }
                        if let Some(tid) = imp.trait_id
                            && let Some(GenericParam::Type { name: tr_p0, .. }) =
                                sema.traits[tid.0 as usize].decl.generics.first()
                            && fdecl.ret.as_ref().is_some_and(|rt| {
                                super::ast_util::type_expr_mentions_ident(rt, tr_p0)
                            })
                        {
                            return false;
                        }
                        true
                    };
                if found_tr.is_none()
                    && !local_generic_tids.is_empty()
                    && let Some(ok_ty) = self.try_ok_hint.or_else(|| {
                        expected.map(|exp| {
                            if let Some((egid, emargs)) = self.sema.mono_type_origin.get(&exp)
                                && (Some(*egid) == self.sema.core_result_gid()
                                    || Some(*egid) == self.sema.core_option_gid())
                                && let Some(&MonoArg::Type(inner_ok)) = emargs.first()
                            {
                                inner_ok
                            } else {
                                exp
                            }
                        })
                    })
                {
                    for &ltid in &local_generic_tids {
                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(ltid),
                            &[ok_ty],
                            true,
                        ) && !exp_ty_unbound_arg0(self.sema, m.0, &m.2)
                        {
                            found_tr = Some(m);
                            break;
                        }
                    }
                }
                let check_out_of_scope = !local_generic_tids.is_empty()
                    && !matches!(
                        method,
                        "into"
                            | "try_into"
                            | "into_deserializer"
                            | "as_ref"
                            | "as_mut"
                            | "borrow"
                            | "borrow_mut"
                    );
                let is_out_of_scope_tr =
                    |sema: &Sema, mod_id: usize, impl_tid: Option<TraitId>, fidx: usize| -> bool {
                        check_out_of_scope
                            && sema.trait_impls[fidx].trait_id.is_some_and(|ftid| {
                                impl_tid != Some(ftid)
                                    && !sema.modules[mod_id].traits.values().any(|&t| t == ftid)
                            })
                    };
                if found_tr.is_none()
                    && !matches!(method, "into" | "try_into")
                    && let Some(itid) = self.impl_trait_id
                {
                    let it_mod = self.sema.traits[itid.0 as usize].mod_id;
                    let mut assoc_bound_tids: Vec<TraitId> = Vec::new();
                    for it in &self.sema.traits[itid.0 as usize].decl.items {
                        if let TraitItem::Type {
                            trait_bound_args, ..
                        } = it
                        {
                            for (bp, _) in trait_bound_args {
                                if let Some(tid) = self.sema.resolve_trait_path(bp, it_mod)
                                    && !assoc_bound_tids.contains(&tid)
                                {
                                    assoc_bound_tids.push(tid);
                                }
                            }
                        }
                    }
                    let mut ab_matches = Vec::new();
                    for tid in assoc_bound_tids {
                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            Some(tid),
                            &[],
                            true,
                        ) && m.2.params.len() == args.len() + 1
                        {
                            ab_matches.push(m);
                        }
                    }
                    if ab_matches.len() == 1 {
                        found_tr = ab_matches.into_iter().next();
                    }
                }
                if found_tr.is_none() && !matches!(method, "into" | "try_into") {
                    found_tr = self.find_trait_method_by_sig(
                        tr_self,
                        method,
                        ty_args.len(),
                        args,
                        expected,
                    );
                    if let Some((fidx, ..)) = found_tr
                        && is_out_of_scope_tr(self.sema, self.mod_id, self.impl_trait_id, fidx)
                    {
                        found_tr = None;
                    }
                }
                if found_tr.is_none()
                    && args.len() == 1
                    && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                {
                    found_tr = self.find_ref_aware_trait_method(tr_self, method, aty, true);
                    if let Some((fidx, ..)) = found_tr
                        && is_out_of_scope_tr(self.sema, self.mod_id, self.impl_trait_id, fidx)
                    {
                        found_tr = None;
                    }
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
                    if found_tr.is_none() && method != "try_into" {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[exp_ty],
                            true,
                        );
                        if let Some((fidx, _, ref fdecl, ..)) = found_tr
                            && (is_out_of_scope_tr(
                                self.sema,
                                self.mod_id,
                                self.impl_trait_id,
                                fidx,
                            ) || exp_ty_unbound_arg0(self.sema, fidx, fdecl))
                        {
                            found_tr = None;
                        }
                    }
                    if found_tr.is_none()
                        && args.len() == 1
                        && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[aty, exp_ty],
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
                        if let Some((fidx, _, ref fdecl, ..)) = found_tr
                            && (is_out_of_scope_tr(
                                self.sema,
                                self.mod_id,
                                self.impl_trait_id,
                                fidx,
                            ) || exp_ty_unbound_arg0(self.sema, fidx, fdecl))
                        {
                            found_tr = None;
                        }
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
                        let target_ok = ok_v.fields[0].ty;
                        let has_try_from = self
                            .sema
                            .core_trait_id("convert", "TryFrom")
                            .is_some_and(|tf_tid| {
                                self.sema
                                    .find_trait_impl_method_with_trait_args(
                                        target_ok,
                                        "try_from",
                                        Some(tf_tid),
                                        &[tr_self],
                                    )
                                    .is_some()
                            });
                        if !has_try_from {
                            found_tr = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(ti_tid),
                                &[target_ok],
                                true,
                            );
                        }
                    }
                    if found_tr.is_none()
                        && let Some((_, exp_margs)) =
                            self.sema.mono_type_origin.get(&exp_ty).cloned()
                        && exp_margs.len() == 1
                        && let MonoArg::Type(inner_arg) = exp_margs[0]
                    {
                        found_tr = self.sema.find_trait_impl_method_ex(
                            tr_self,
                            method,
                            None,
                            &[inner_arg],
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
                if found_tr.is_none() && method != "try_into" && !local_generic_tids.is_empty() {
                    self.sema.sync_trait_impl_index();
                    let mut gen_matches = Vec::new();
                    for &tid in &local_generic_tids {
                        let cands = self.sema.collect_trait_impl_candidates(tid, tr_self);
                        let mut matching_impls = 0usize;
                        for imp_idx in cands {
                            let (rt, imp_mod, blk) = {
                                let imp = &self.sema.trait_impls[imp_idx];
                                (
                                    imp.resolved_target,
                                    imp.mod_id,
                                    alloc::rc::Rc::clone(&imp.block),
                                )
                            };
                            let matches_self = rt == Some(tr_self)
                                || (rt.is_none()
                                    && self
                                        .sema
                                        .match_impl_target(
                                            &blk.generics,
                                            &blk.target,
                                            tr_self,
                                            imp_mod,
                                        )
                                        .is_some());
                            if matches_self {
                                matching_impls += 1;
                                if matching_impls > 1 {
                                    break;
                                }
                            }
                        }
                        if matching_impls == 1
                            && let Some(m) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(tid),
                                &[],
                                true,
                            )
                            && m.2.params.len() == args.len() + 1
                        {
                            gen_matches.push(m);
                        }
                    }
                    if gen_matches.len() == 1 {
                        found_tr = gen_matches.into_iter().next();
                    }
                }
                if found_tr.is_none()
                    && method == "try_into"
                    && args.is_empty()
                    && let Some(ti_tid) = self.sema.core_trait_id("convert", "TryInto")
                    && let Some(target_ok) = expected
                        .and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        })
                        .or(self.try_ok_hint)
                {
                    let has_try_from =
                        self.sema
                            .core_trait_id("convert", "TryFrom")
                            .is_some_and(|tf_tid| {
                                self.sema
                                    .find_trait_impl_method_with_trait_args(
                                        target_ok,
                                        "try_from",
                                        Some(tf_tid),
                                        &[tr_self],
                                    )
                                    .is_some()
                            });
                    if has_try_from {
                        continue;
                    }
                    found_tr = self.sema.find_trait_impl_method_ex(
                        tr_self,
                        method,
                        Some(ti_tid),
                        &[target_ok],
                        true,
                    );
                }
                if found_tr.is_none()
                    && method == "into_deserializer"
                    && args.is_empty()
                    && let Some(err_ty) = self.try_err_hint.or_else(|| {
                        if !self.is_inferring_ret
                            && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                        {
                            et.variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)
                        } else {
                            None
                        }
                    })
                {
                    found_tr =
                        self.sema
                            .find_trait_impl_method_ex(tr_self, method, None, &[err_ty], true);
                }
                if found_tr.is_none() {
                    // Prefer non-generic traits explicitly in scope in the current module/block
                    // over foreign traits (e.g. `use crate::util::primitives::IteratorIndexExt`).
                    let mut local_tids: Vec<TraitId> = Vec::new();
                    for &tid in self.sema.modules[self.mod_id].traits.values() {
                        let tr = &self.sema.traits[tid.0 as usize];
                        if tr.decl.generics.is_empty()
                            && tr.decl.items.iter().any(|it| {
                                matches!(
                                    it,
                                    TraitItem::Fn(f)
                                        if f.name == method && f.generics.len() >= ty_args.len()
                                )
                            })
                            && !local_tids.contains(&tid)
                        {
                            local_tids.push(tid);
                        }
                    }
                    if let Some(itid) = self.impl_trait_id {
                        for tid in self.sema.collect_supertraits(itid) {
                            let tr = &self.sema.traits[tid.0 as usize];
                            if tr.decl.generics.is_empty()
                                && tr.decl.items.iter().any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == method
                                                && f.generics.len() >= ty_args.len()
                                    )
                                })
                                && !local_tids.contains(&tid)
                            {
                                local_tids.push(tid);
                            }
                        }
                    }
                    local_tids.sort_unstable();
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
                    if matches_found.len() > 1 && !args.is_empty() {
                        let arg_is_non_callable: Vec<bool> = args
                            .iter()
                            .map(|a| {
                                if super::ast_util::expr_is_closure_like(a) {
                                    return false;
                                }
                                let Some(aty) = self.quick_infer_expr_ty(a) else {
                                    return false;
                                };
                                let inner = self.sema.types.deref_inner(aty).unwrap_or(aty);
                                !matches!(
                                    self.sema.types.get(inner),
                                    TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                                ) && !self.sema.closures.contains_key(&inner)
                                    && self.sema.core_trait_id("ops", "FnOnce").is_none_or(|ftid| {
                                        self.sema
                                            .find_trait_impl_method(inner, "call_once", Some(ftid))
                                            .is_none()
                                    })
                            })
                            .collect();
                        let filtered: Vec<_> = matches_found
                            .iter()
                            .filter(|(_, _, fdecl, _, _, _)| {
                                let typed_ps: Vec<&TypeExpr> = fdecl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        _ => None,
                                    })
                                    .collect();
                                if typed_ps.len() != args.len() {
                                    return false;
                                }
                                for (pte, &non_call) in
                                    typed_ps.iter().zip(arg_is_non_callable.iter())
                                {
                                    if !non_call {
                                        continue;
                                    }
                                    let expects_fn = match &pte.kind {
                                        TypeExprKind::ImplFn(_) => true,
                                        TypeExprKind::Path { segs, args: pa }
                                            if segs.len() == 1 && pa.is_empty() =>
                                        {
                                            fdecl.generics.iter().any(|gp| {
                                                matches!(
                                                    gp,
                                                    GenericParam::Type { name, fn_bound: Some(_), .. }
                                                        if name == &segs[0]
                                                )
                                            })
                                        }
                                        _ => false,
                                    };
                                    if expects_fn {
                                        return false;
                                    }
                                }
                                true
                            })
                            .cloned()
                            .collect();
                        if !filtered.is_empty() {
                            matches_found = filtered;
                        }
                    }
                    if matches_found.len() > 1 {
                        let arity_ok: Vec<_> = matches_found
                            .iter()
                            .filter(|m| m.2.params.len() == args.len() + 1)
                            .cloned()
                            .collect();
                        if !arity_ok.is_empty() {
                            matches_found = arity_ok;
                        }
                    }
                    if matches_found.len() == 1 {
                        if matches_found[0].2.params.len() == args.len() + 1 {
                            found_tr = matches_found.into_iter().next();
                        }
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
                        if found_tr.is_none()
                            && let Some(itid) = self.impl_trait_id
                        {
                            let it_mod = self.sema.traits[itid.0 as usize].mod_id;
                            let assoc_bound_tids: Vec<TraitId> = self.sema.traits[itid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .filter_map(|it| match it {
                                    TraitItem::Type {
                                        trait_bound_args, ..
                                    } => Some(trait_bound_args.clone()),
                                    _ => None,
                                })
                                .flatten()
                                .filter_map(|(bp, _)| self.sema.resolve_trait_path(&bp, it_mod))
                                .collect();
                            if !assoc_bound_tids.is_empty() {
                                found_tr = matches_found
                                    .iter()
                                    .find(|(imp_idx, _, _, _, _, _)| {
                                        self.sema.trait_impls[*imp_idx]
                                            .trait_id
                                            .is_some_and(|tid| assoc_bound_tids.contains(&tid))
                                    })
                                    .cloned();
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
                                                if segs.len() == 1
                                                    && args.is_empty()
                                                    && imp.block.generics.iter().any(|gp| {
                                                        matches!(
                                                            gp,
                                                            GenericParam::Type { name, .. }
                                                                if name == &segs[0]
                                                        )
                                                    })
                                        )
                                })
                                .cloned()
                                .or_else(|| matches_found.into_iter().next());
                        }
                    }
                }
                if found_tr.is_none()
                    && !local_generic_tids.is_empty()
                    && !matches!(
                        method,
                        "into"
                            | "try_into"
                            | "into_deserializer"
                            | "as_ref"
                            | "as_mut"
                            | "borrow"
                            | "borrow_mut"
                    )
                {
                    self.sema.sync_trait_impl_index();
                    let mut gen_matches = Vec::new();
                    for &tid in &local_generic_tids {
                        let cands = self.sema.collect_trait_impl_candidates(tid, tr_self);
                        let mut matching_impls = 0usize;
                        let mut concrete_matching_impls = 0usize;
                        for imp_idx in cands {
                            let (rt, imp_mod, blk) = {
                                let imp = &self.sema.trait_impls[imp_idx];
                                (
                                    imp.resolved_target,
                                    imp.mod_id,
                                    alloc::rc::Rc::clone(&imp.block),
                                )
                            };
                            let is_blanket_target = rt.is_none()
                                && matches!(
                                    &blk.target.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1
                                            && args.is_empty()
                                            && blk.generics.iter().any(|gp| {
                                                matches!(
                                                    gp,
                                                    GenericParam::Type { name, .. }
                                                        if name == &segs[0]
                                                )
                                            })
                                );
                            let c_targs = blk
                                .trait_path
                                .as_ref()
                                .map_or(&[][..], |(_, a)| a.as_slice());
                            let matches_self = rt == Some(tr_self)
                                || (rt.is_none()
                                    && self
                                        .sema
                                        .match_impl_target_with_trait_args_where(
                                            &blk.generics,
                                            &blk.target,
                                            tr_self,
                                            Some(tid),
                                            c_targs,
                                            &[],
                                            &blk.where_assoc_bounds,
                                            &blk.where_trait_bounds,
                                            imp_mod,
                                            true,
                                        )
                                        .is_some());
                            if matches_self {
                                matching_impls += 1;
                                if !is_blanket_target {
                                    concrete_matching_impls += 1;
                                    if concrete_matching_impls > 1 {
                                        break;
                                    }
                                }
                            }
                        }
                        if (concrete_matching_impls == 1
                            || (concrete_matching_impls == 0 && matching_impls == 1))
                            && let Some(m) = self.sema.find_trait_impl_method_ex(
                                tr_self,
                                method,
                                Some(tid),
                                &[],
                                true,
                            )
                            && m.2.params.len() == args.len() + 1
                        {
                            gen_matches.push(m);
                        }
                    }
                    if gen_matches.len() == 1 {
                        found_tr = gen_matches.into_iter().next();
                    }
                }
                if found_tr.is_none() {
                    let deref_has_str_builtin = {
                        let base_ty = self.sema.types.deref_inner(tr_self).unwrap_or(tr_self);
                        self.sema.is_string_ty(base_ty)
                            && matches!(
                                method,
                                "find"
                                    | "rfind"
                                    | "contains"
                                    | "starts_with"
                                    | "ends_with"
                                    | "strip_prefix"
                                    | "strip_suffix"
                                    | "trim_prefix"
                                    | "trim_suffix"
                                    | "split"
                                    | "rsplit"
                                    | "split_once"
                                    | "rsplit_once"
                                    | "splitn"
                                    | "rsplitn"
                                    | "split_terminator"
                                    | "rsplit_terminator"
                                    | "split_inclusive"
                                    | "split_whitespace"
                                    | "split_ascii_whitespace"
                                    | "trim"
                                    | "trim_start"
                                    | "trim_end"
                                    | "trim_matches"
                                    | "trim_start_matches"
                                    | "trim_end_matches"
                                    | "matches"
                                    | "rmatches"
                                    | "match_indices"
                                    | "rmatch_indices"
                                    | "replace"
                                    | "replacen"
                                    | "chars"
                                    | "char_indices"
                                    | "bytes"
                                    | "lines"
                                    | "encode_utf16"
                                    | "is_ascii"
                                    | "is_char_boundary"
                                    | "eq_ignore_ascii_case"
                                    | "to_ascii_lowercase"
                                    | "to_ascii_uppercase"
                                    | "to_lowercase"
                                    | "to_uppercase"
                                    | "repeat"
                                    | "parse"
                                    | "escape_debug"
                                    | "escape_default"
                                    | "escape_unicode"
                            )
                    };
                    if !deref_has_str_builtin {
                        let op_arg_ty = if args.len() == 1
                            && matches!(
                                method,
                                "add"
                                    | "sub"
                                    | "mul"
                                    | "div"
                                    | "rem"
                                    | "bitand"
                                    | "bitor"
                                    | "bitxor"
                                    | "shl"
                                    | "shr"
                                    | "add_assign"
                                    | "sub_assign"
                                    | "mul_assign"
                                    | "div_assign"
                                    | "rem_assign"
                                    | "bitand_assign"
                                    | "bitor_assign"
                                    | "bitxor_assign"
                                    | "shl_assign"
                                    | "shr_assign"
                                    | "set"
                            ) {
                            self.quick_infer_expr_ty(&args[0])
                        } else {
                            None
                        };
                        found_tr = op_arg_ty
                            .and_then(|a0| {
                                self.sema.find_trait_impl_method_ex(
                                    tr_self,
                                    method,
                                    None,
                                    &[a0],
                                    true,
                                )
                            })
                            .or_else(|| {
                                if method == "try_into"
                                    || (matches!(method, "as_ref" | "as_mut")
                                        && matches!(
                                            self.sema.types.get(tr_self),
                                            TypeKind::Ref { inner, .. }
                                                if !self.sema.types.is_unsized(*inner)
                                        ))
                                {
                                    return None;
                                }
                                if !local_generic_tids.is_empty()
                                    && !matches!(
                                        method,
                                        "into"
                                            | "try_into"
                                            | "into_deserializer"
                                            | "as_ref"
                                            | "as_mut"
                                            | "borrow"
                                            | "borrow_mut"
                                    )
                                {
                                    for &ltid in &local_generic_tids {
                                        if !self.sema.traits[ltid.0 as usize]
                                            .decl
                                            .items
                                            .iter()
                                            .any(|it| {
                                                matches!(it, TraitItem::Fn(fd) if fd.name == method)
                                            })
                                        {
                                            continue;
                                        }
                                        if let Some(m) = self.sema.find_trait_impl_method_ex(
                                            tr_self,
                                            method,
                                            Some(ltid),
                                            &[],
                                            true,
                                        ) && m.2.params.len() == args.len() + 1
                                        {
                                            return Some(m);
                                        }
                                    }
                                }
                                self.sema.find_trait_impl_method_ex(
                                    tr_self,
                                    method,
                                    None,
                                    &[],
                                    true,
                                )
                            })
                            .or_else(|| {
                                for (_, bargs) in &param_bound_hints {
                                    if bargs.is_empty() {
                                        continue;
                                    }
                                    if let Some(m) = self.sema.find_trait_impl_method_ex(
                                        tr_self, method, None, bargs, true,
                                    ) {
                                        return Some(m);
                                    }
                                }
                                None
                            });
                        if let Some((ref f_idx, _, ref fdecl, _, _, _)) = found_tr
                            && (fdecl.params.len() != args.len() + 1
                                || fdecl.generics.len() < ty_args.len())
                        {
                            let bad_tid = self.sema.trait_impls[*f_idx].trait_id;
                            let alt_tids: Vec<TraitId> = self
                                .sema
                                .traits
                                .iter()
                                .enumerate()
                                .filter_map(|(i, tr)| {
                                    let tid = TraitId(i as u32);
                                    (Some(tid) != bad_tid
                                        && tr.decl.items.iter().any(|it| {
                                            matches!(
                                                it,
                                                TraitItem::Fn(f)
                                                    if f.name == method
                                                        && f.params.len() == args.len() + 1
                                                        && f.generics.len() >= ty_args.len()
                                            )
                                        }))
                                    .then_some(tid)
                                })
                                .collect();
                            let mut alt_found = None;
                            for alt_tid in alt_tids {
                                if let Some(m) = self.sema.find_trait_impl_method_ex(
                                    tr_self,
                                    method,
                                    Some(alt_tid),
                                    &[],
                                    true,
                                ) {
                                    alt_found = Some(m);
                                    break;
                                }
                            }
                            if alt_found.is_some() {
                                found_tr = alt_found;
                            } else {
                                let base_deref = self
                                    .sema
                                    .types
                                    .deref_inner(target_self)
                                    .unwrap_or(target_self);
                                if self
                                    .sema
                                    .core_trait_id("ops", "Deref")
                                    .and_then(|dtid| {
                                        self.sema.resolve_assoc_type(
                                            base_deref,
                                            Some(dtid),
                                            "Target",
                                        )
                                    })
                                    .is_some()
                                {
                                    found_tr = None;
                                }
                            }
                        }
                        if let Some((ref f_idx, _, ref fdecl, _, _, _)) = found_tr
                            && !args.is_empty()
                        {
                            let expects_fn_mismatch = {
                                let typed_ps: Vec<&TypeExpr> = fdecl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        _ => None,
                                    })
                                    .collect();
                                typed_ps.len() == args.len()
                                    && typed_ps.iter().zip(args.iter()).any(|(pte, a)| {
                                        let wants_fn = match &pte.kind {
                                            TypeExprKind::ImplFn(_) => true,
                                            TypeExprKind::Path { segs, args: pa }
                                                if segs.len() == 1 && pa.is_empty() =>
                                            {
                                                fdecl.generics.iter().any(|gp| {
                                                    matches!(
                                                        gp,
                                                        GenericParam::Type { name, fn_bound: Some(_), .. }
                                                            if name == &segs[0]
                                                    )
                                                })
                                            }
                                            _ => false,
                                        };
                                        if !wants_fn || super::ast_util::expr_is_closure_like(a) {
                                            return false;
                                        }
                                        let Some(aty) = self.quick_infer_expr_ty(a) else {
                                            return false;
                                        };
                                        let inner = self.sema.types.deref_inner(aty).unwrap_or(aty);
                                        !matches!(
                                            self.sema.types.get(inner),
                                            TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                                        ) && !self.sema.closures.contains_key(&inner)
                                            && self
                                                .sema
                                                .core_trait_id("ops", "FnOnce")
                                                .is_none_or(|ftid| {
                                                    self.sema
                                                        .find_trait_impl_method(
                                                            inner,
                                                            "call_once",
                                                            Some(ftid),
                                                        )
                                                        .is_none()
                                                })
                                    })
                            };
                            if expects_fn_mismatch {
                                let bad_tid = self.sema.trait_impls[*f_idx].trait_id;
                                let alt_tids: Vec<TraitId> = self
                                    .sema
                                    .traits
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(i, tr)| {
                                        let tid = TraitId(i as u32);
                                        (Some(tid) != bad_tid
                                            && tr.decl.items.iter().any(|it| {
                                                matches!(it, TraitItem::Fn(f) if f.name == method)
                                            }))
                                        .then_some(tid)
                                    })
                                    .collect();
                                for alt_tid in alt_tids {
                                    if let Some(m) = self.sema.find_trait_impl_method_ex(
                                        tr_self,
                                        method,
                                        Some(alt_tid),
                                        &[],
                                        true,
                                    ) {
                                        found_tr = Some(m);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                // Disambiguate multiple impls of the same generic trait for `tr_self`
                // (e.g. `ArraySplitMap<I, O, 4, 4>` vs `ArraySplitMap<I, O, 8, 2>` for `[u8; 16]`)
                // using concrete callable argument parameter types or expected return array length.
                if let Some((cur_idx, ref cur_subst, ref cur_fdecl, _, cur_mod, _)) = found_tr
                    && !args.is_empty()
                    && let Some(cur_tid) = self.sema.trait_impls[cur_idx].trait_id
                {
                    let cur_typed_ps: Vec<&TypeExpr> = cur_fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    let extract_fn_bound = |fdecl: &FnDecl, pte: &TypeExpr| -> Option<FnBound> {
                        match &pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb.clone()),
                            TypeExprKind::Path { segs, args: pargs }
                                if segs.len() == 1 && pargs.is_empty() =>
                            {
                                fdecl.generics.iter().find_map(|g| match g {
                                    GenericParam::Type {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } if name == &segs[0] => Some(fb.clone()),
                                    _ => None,
                                })
                            }
                            _ => None,
                        }
                    };
                    let impl_fn_slot = cur_typed_ps.iter().zip(args.iter()).enumerate().find_map(
                        |(pi, (pte, a))| {
                            let fb = extract_fn_bound(cur_fdecl, pte)?;
                            if !fb.params.is_empty() && !super::ast_util::expr_is_closure_like(a) {
                                Some((pi, fb))
                            } else {
                                None
                            }
                        },
                    );
                    if let Some((pi, cur_fb)) = impl_fn_slot
                        && let Ok(ha) = self.check_expr(&args[pi], None)
                        && let Some(arg_fps) = match self.sema.types.get(ha.ty).clone() {
                            TypeKind::FnPtr(fp) => Some(fp.params),
                            TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, _)| ps),
                            _ => self.sema.closures.get(&ha.ty).map(|c| c.params.clone()),
                        }
                        && arg_fps.len() == cur_fb.params.len()
                    {
                        let fb_matches =
                            |this: &mut Self, fb: &FnBound, sub: &SubstEnv, fmod: usize| -> bool {
                                fb.params.iter().zip(arg_fps.iter()).all(|(pte, &ap)| {
                                    this.try_resolve_under(
                                        pte,
                                        fmod,
                                        Some(tr_self),
                                        Some(sub),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                    .is_none_or(|rp| rp == ap)
                                })
                            };
                        if !fb_matches(self, &cur_fb, cur_subst, cur_mod) {
                            self.sema.sync_trait_impl_index();
                            let cands = self.sema.collect_trait_impl_candidates(cur_tid, tr_self);
                            for cidx in cands {
                                if cidx == cur_idx {
                                    continue;
                                }
                                let cimp = self.sema.trait_impls[cidx].clone();
                                let c_targs = cimp
                                    .block
                                    .trait_path
                                    .as_ref()
                                    .map_or(&[][..], |(_, a)| a.as_slice());
                                let Some(csub) = self.sema.match_impl_target_with_trait_args_ex(
                                    &cimp.block.generics,
                                    &cimp.block.target,
                                    tr_self,
                                    cimp.trait_id,
                                    c_targs,
                                    &[],
                                    cimp.mod_id,
                                    true,
                                ) else {
                                    continue;
                                };
                                let Some((cfdecl, cfattrs, cfmod, cffile)) =
                                    self.sema.lookup_trait_impl_or_default_method(&cimp, method)
                                else {
                                    continue;
                                };
                                let c_pte = cfdecl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        _ => None,
                                    })
                                    .nth(pi);
                                if let Some(c_pte) = c_pte
                                    && let Some(cfb) = extract_fn_bound(&cfdecl, c_pte)
                                    && cfb.params.len() == arg_fps.len()
                                    && fb_matches(self, &cfb, &csub, cfmod)
                                {
                                    found_tr = Some((cidx, csub, cfdecl, cfattrs, cfmod, cffile));
                                    break;
                                }
                            }
                        }
                    }
                }
                if let Some((impl_idx, mut impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_tr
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
                    if method == "to_owned"
                        && self.sema.trait_impls[impl_idx].trait_id
                            == self.sema.core_trait_id("borrow", "ToOwned")
                        && let Some(clone_tid) = self.sema.core_trait_id("clone", "Clone")
                    {
                        let check_clone_ty = match &self.sema.trait_impls[impl_idx].block.target.kind
                        {
                            TypeExprKind::Path { segs, args: targs }
                                if segs.len() == 1
                                    && targs.is_empty()
                                    && self.sema.trait_impls[impl_idx].block.generics.iter().any(
                                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                                    ) =>
                            {
                                Some(tr_self)
                            }
                            TypeExprKind::Slice(_) => {
                                let elem_opt = match *self.sema.types.get(tr_self) {
                                    TypeKind::Slice(elem) => Some(elem),
                                    _ => None,
                                };
                                elem_opt.filter(|&elem| self.sema.type_needs_drop(elem))
                            }
                            _ => None,
                        };
                        if let Some(cty) = check_clone_ty
                            && !self.sema.type_implements_trait(cty, clone_tid)
                        {
                            continue;
                        }
                    }
                    if let Some(wr) = want_ref_opt
                        && *is_ref != wr
                    {
                        continue;
                    }
                    // If a trait method matched `&T` (e.g. blanket `impl<T: StableOrd> StableCompare for T`
                    // on `&WorkProductId`), whose 2nd param expects `&Self` (`&&WorkProductId`), while the
                    // argument has type `&T` (`&WorkProductId`) and `T` itself implements the trait, skip
                    // `&T` so the next auto-deref step resolves on `T` cleanly.
                    if let TypeKind::Ref {
                        inner: self_inner, ..
                    } = self.sema.types.get(tr_self).clone()
                        && args.len() == 1
                        && fdecl.params.len() == 2
                        && let FnParam::Typed { ty: p1_te, .. } = &fdecl.params[1]
                        && let Some(p1_ty) = self.try_resolve_under(
                            p1_te,
                            fn_mod,
                            Some(tr_self),
                            Some(&impl_subst),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                        && let Some(arg0_ty) = self.quick_infer_expr_ty(&args[0])
                        && arg0_ty != p1_ty
                        && {
                            let mut d = p1_ty;
                            let mut matched = false;
                            while let Some(in_d) = self.sema.types.deref_inner(d) {
                                d = in_d;
                                if d == arg0_ty {
                                    matched = true;
                                    break;
                                }
                            }
                            matched
                        }
                        && self
                            .sema
                            .find_trait_impl_method_ex(
                                self_inner,
                                method,
                                self.sema.trait_impls[impl_idx].trait_id,
                                &[],
                                true,
                            )
                            .is_some()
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
                    if tr_self != target_self
                        && !*is_ref
                        && matches!(self.sema.types.get(target_self), TypeKind::Ref { .. })
                        && !matches!(self.sema.types.get(tr_self), TypeKind::Ref { .. })
                        && self.sema.type_needs_drop(tr_self)
                    {
                        continue;
                    }
                    let eff_hrecv = if tr_self != target_self {
                        match self.sema.types.get(tr_self).clone() {
                            TypeKind::Ref { mutable, inner }
                                if !*is_ref && inner == target_self =>
                            {
                                self.make_ref_expr(hrecv, mutable, tr_self, recv_span)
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
                    if let Some(tid) = self.sema.trait_impls[impl_idx].trait_id {
                        let tr_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                        let tr_name = self.sema.traits[tid.0 as usize].decl.name.clone();
                        let imp_targs = self.sema.trait_impls[impl_idx]
                            .block
                            .trait_path
                            .as_ref()
                            .map(|(_, a)| a.clone())
                            .unwrap_or_default();
                        let bind_slot = |sub: &mut SubstEnv, idx: usize, ty: TypeId| {
                            if let Some(GenericParam::Type { name, .. }) = tr_gens.get(idx) {
                                sub.types.entry(name.clone()).or_insert(ty);
                            }
                            if let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args: pa },
                                ..
                            })) = imp_targs.get(idx)
                                && segs.len() == 1
                                && pa.is_empty()
                                && impl_generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                                })
                            {
                                sub.types.entry(segs[0].clone()).or_insert(ty);
                            }
                        };
                        let mut cur_hir = &eff_hrecv;
                        while let HirExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                            expr: inner,
                        } = &cur_hir.kind
                        {
                            cur_hir = inner;
                        }
                        let recv_var = if let HirExprKind::Local(lid) = cur_hir.kind {
                            self.locals.get(lid.0 as usize).map(|l| l.name.as_str())
                        } else {
                            None
                        };
                        if let Some(bargs) = recv_var
                            .and_then(|vn| self.param_trait_bound_hints.get(vn))
                            .and_then(|hs| {
                                hs.iter()
                                    .find(|(t, a)| *t == tid && !a.is_empty())
                                    .map(|(_, a)| a.clone())
                            })
                            .or_else(|| {
                                self.ty_trait_bound_hints
                                    .get(&tr_self)
                                    .or_else(|| self.ty_trait_bound_hints.get(&target_self))
                                    .and_then(|hs| {
                                        hs.iter()
                                            .find(|(t, a)| *t == tid && !a.is_empty())
                                            .map(|(_, a)| a.clone())
                                    })
                            })
                        {
                            for (bi, &bty) in bargs.iter().enumerate() {
                                bind_slot(&mut impl_subst, bi, bty);
                            }
                        }
                        if tr_name == "Parser"
                            && method != "parse_next"
                            && tr_gens.len() >= 3
                            && self.sema.traits[tid.0 as usize].decl.items.iter().any(
                                |it| matches!(it, TraitItem::Fn(fd) if fd.name == "parse_next"),
                            )
                            && let Some((nom_i, nom_e)) = self.nom_parser_ie
                        {
                            let imp_target = self.sema.trait_impls[impl_idx].block.target.clone();
                            let force_bind_slot = |sub: &mut SubstEnv, idx: usize, ty: TypeId| {
                                if let Some(GenericParam::Type { name, .. }) = tr_gens.get(idx)
                                    && !impl_generics.iter().any(|gp| {
                                        matches!(gp, GenericParam::Type { name: gn, .. } if gn == name)
                                    })
                                {
                                    sub.types.entry(name.clone()).or_insert(ty);
                                }
                                if let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs, args: pa },
                                    ..
                                })) = imp_targs.get(idx)
                                    && segs.len() == 1
                                    && pa.is_empty()
                                    && impl_generics.iter().any(|gp| {
                                        matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                                    })
                                {
                                    if !super::ast_util::type_expr_mentions_ident(
                                        &imp_target,
                                        &segs[0],
                                    ) {
                                        sub.types.insert(segs[0].clone(), ty);
                                    } else {
                                        sub.types.entry(segs[0].clone()).or_insert(ty);
                                    }
                                }
                            };
                            let eff_nom_e = self.unwrap_winnow_parser_err(tid, nom_e);
                            force_bind_slot(&mut impl_subst, 0, nom_i);
                            force_bind_slot(&mut impl_subst, 2, eff_nom_e);
                            if let Some(out_ty) =
                                self.resolve_winnow_parser_output(tr_self, nom_i, nom_e, 0)
                            {
                                force_bind_slot(&mut impl_subst, 1, out_ty);
                                if self.sema.trait_impl_uses_default_method(
                                    &self.sema.trait_impls[impl_idx],
                                    method,
                                ) {
                                    for (idx, ty) in [(0, nom_i), (1, out_ty), (2, eff_nom_e)] {
                                        if let Some(GenericParam::Type { name, .. }) =
                                            tr_gens.get(idx)
                                        {
                                            impl_subst.types.insert(name.clone(), ty);
                                        }
                                    }
                                    impl_subst.trait_header_bound = true;
                                }
                            }
                        }
                    }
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
            if expected.is_none()
                && let Some((ep_mod, ep_te, _)) = self.expected_partial_ty.clone().or_else(|| {
                    self.is_inferring_ret
                        .then(|| self.partial_rpit_ret.clone())
                        .flatten()
                })
                && let TypeExprKind::Path { segs, .. } = &ep_te.kind
                && let Some(raw_gid) = self.sema.resolve_generic_type_path(segs, ep_mod)
                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
            {
                let eff_gid = self.unwrap_generic_type_alias(raw_gid);
                self.sema.sync_trait_impl_index();
                let from_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&from_tid)
                    .cloned()
                    .unwrap_or_default();
                let mut inferred_target: Option<TypeId> = None;
                for &cand_src in &[hrecv.ty, stripped_for_into.ty] {
                    if inferred_target.is_some() {
                        break;
                    }
                    for &idx in &from_idxs {
                        let (imp_mod, imp_gens, imp_target, imp_targs) = {
                            let imp = &self.sema.trait_impls[idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map_or_else(Vec::new, |(_, a)| a.clone()),
                            )
                        };
                        let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                            continue;
                        };
                        if !self
                            .sema
                            .resolve_generic_type_path(tsegs, imp_mod)
                            .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_gid)
                        {
                            continue;
                        }
                        let Some(GenericArg::Type(arg_te)) = imp_targs.first() else {
                            continue;
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            arg_te, cand_src, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                        );
                        if let Some(resolved_arg) =
                            self.try_resolve_under(arg_te, imp_mod, None, None, &inf_t, &inf_c)
                            && resolved_arg == cand_src
                            && let Some(resolved_target) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            inferred_target = Some(resolved_target);
                            break;
                        }
                    }
                }
                if let Some(target_ty) = inferred_target
                    && let Some(res) =
                        self.try_emit_into_expr(&hrecv, &stripped_for_into, Some(target_ty), span)?
                {
                    return Ok(res);
                }
            }
            if expected.is_none()
                && matches!(
                    self.sema.types.get(stripped_for_into.ty),
                    TypeKind::Enum(et) if et.variants.is_empty()
                )
            {
                return Ok(stripped_for_into);
            }
        }
        // 5a2. Built-in `.try_into()` via `TryFrom<Self>::try_from` (e.g. `usize::try_into()`
        // or `TryInto::<i32>::try_into(self)`).
        if method == "try_into"
            && args.is_empty()
            && ty_args.len() <= 1
            && let Some(target_ok) = ty_args
                .first()
                .and_then(|ga| match ga {
                    GenericArg::Type(te) if !super::type_expr_has_infer(te) => {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                    }
                    _ => None,
                })
                .or_else(|| {
                    expected.and_then(|exp_ty| match self.sema.types.get(exp_ty) {
                        TypeKind::Enum(et) => et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty),
                        _ => None,
                    })
                })
                .or(self.try_ok_hint)
        {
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
                        if self.sema.type_needs_drop(stripped_for_ti.ty)
                            && stripped_for_ti.ty != hrecv.ty
                        {
                            None
                        } else {
                            self.sema.find_trait_impl_method_with_trait_args(
                                target_ok,
                                "try_from",
                                Some(tf_tid),
                                &[stripped_for_ti.ty],
                            )
                        }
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

        // Try `.into()` before Deref auto-forwarding so owned types like `String` / `Vec<T>`
        // convert via `From<String>` / `From<Vec<T>>` instead of borrowing `&str` / `&[T]`.
        if method == "into"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.try_emit_into_expr(&hrecv, &stripped_recv, expected, span)?
        {
            return Ok(res);
        }

        if method == "to_string"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(res) = self.emit_to_string_expr(stripped_recv.clone(), span)?
        {
            return Ok(res);
        }

        // 5b. Smart-pointer / container Deref auto-forwarding (`Box<T>`, `Rc<T>`, `Arc<T>`, `Vec<T>`, `String`).
        if deref_depth < 12 {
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
                && let Some((val_idx, val_field)) = ib
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.name == "value")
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
                        field_idx: val_idx,
                        offset: val_field.offset,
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
                let sref = if is_mut_ref && self.method_needs_mut_self(TY_STR, method) {
                    self.make_string_mut_str_expr(base_recv, recv_span)
                } else {
                    self.make_string_str_expr(base_recv, recv_span)
                };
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
            if let TypeKind::Ref {
                mutable: false,
                inner,
            } = *self.sema.types.get(hrecv.ty)
                && let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                && self.sema.type_needs_drop(elem)
                && !self
                    .sema
                    .core_trait_id("clone", "Clone")
                    .is_some_and(|ctid| self.sema.type_implements_trait(elem, ctid))
            {
                return Ok(hrecv);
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
        fn wraps_dyn_trait(sema: &Sema, mut ty: TypeId) -> bool {
            for _ in 0..6 {
                let leaf = sema.types.peel_single_field_wrappers(ty);
                if matches!(sema.types.get(leaf), TypeKind::DynTrait(_)) {
                    return true;
                }
                if let Some(i) = sema
                    .pin_inner_ty(leaf)
                    .or_else(|| sema.box_inner_ty(leaf))
                    .or_else(|| sema.rc_inner_ty(leaf))
                    .or_else(|| sema.types.deref_inner(leaf))
                {
                    ty = i;
                } else {
                    return false;
                }
            }
            false
        }
        loop {
            if let Some(pin_inner) = self.sema.pin_inner_ty(expr.ty) {
                let span = expr.span;
                expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(expr),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: pin_inner,
                    span,
                };
                continue;
            }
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
            if let Some(inner) = self.sema.rc_inner_ty(expr.ty)
                && wraps_dyn_trait(self.sema, inner)
                && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                    .sema
                    .find_trait_impl_method(expr.ty, "deref", Some(deref_tid))
                && let Ok(fid) = self.instantiate_trait_method_direct(
                    impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, expr.ty, "deref",
                    expr.span,
                )
            {
                let span = expr.span;
                let ref_rc = self.sema.types.intern_ref(false, expr.ty);
                let arg = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: Box::new(expr),
                    },
                    ty: ref_rc,
                    span,
                };
                let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                expr = HirExpr {
                    kind: HirExprKind::CallDirect {
                        callee: fid,
                        args: vec![arg],
                    },
                    ty: ret_ty,
                    span,
                };
                continue;
            }
            match self.sema.types.get(expr.ty).clone() {
                TypeKind::Ref { mutable, inner } => {
                    if let Some(rc_in) = self.sema.rc_inner_ty(inner)
                        && wraps_dyn_trait(self.sema, rc_in)
                        && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                            .sema
                            .find_trait_impl_method(inner, "deref", Some(deref_tid))
                        && let Ok(fid) = self.instantiate_trait_method_direct(
                            impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, fn_file, inner, "deref",
                            expr.span,
                        )
                    {
                        let span = expr.span;
                        let ref_rc = self.sema.types.intern_ref(false, inner);
                        let arg = if mutable {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(expr),
                                },
                                ty: ref_rc,
                                span,
                            }
                        } else {
                            expr
                        };
                        let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                        expr = HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: fid,
                                args: vec![arg],
                            },
                            ty: ret_ty,
                            span,
                        };
                        continue;
                    }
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

    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_emit_dyn_method_call(
        &mut self,
        raw_recv: &HirExpr,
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
        #[derive(Clone, Copy)]
        enum DynSelfKind {
            Borrow,
            Box,
            RcArc,
            PinBox,
            PinRcArc,
            PinRef,
        }
        let dyn_self_kind = match fdecl.params.first() {
            Some(FnParam::Typed {
                pat:
                    Pat {
                        kind: PatKind::Ident { name, .. },
                        ..
                    },
                ty,
                ..
            }) if name == "self" => match &ty.kind {
                TypeExprKind::Path { segs, args, .. } => match segs.last().map(String::as_str) {
                    Some("Box") => DynSelfKind::Box,
                    Some("Arc" | "Rc") => DynSelfKind::RcArc,
                    Some("Pin") => {
                        let inner_owned = args.first().and_then(|ga| match ga {
                            GenericArg::Type(inner_ty) => match &inner_ty.kind {
                                TypeExprKind::Path { segs: isegs, .. } => {
                                    match isegs.last().map(String::as_str) {
                                        Some("Box") => Some(DynSelfKind::PinBox),
                                        Some("Arc" | "Rc") => Some(DynSelfKind::PinRcArc),
                                        _ => None,
                                    }
                                }
                                _ => None,
                            },
                            _ => None,
                        });
                        inner_owned.unwrap_or(DynSelfKind::PinRef)
                    }
                    _ => DynSelfKind::Borrow,
                },
                _ => DynSelfKind::Borrow,
            },
            _ => DynSelfKind::Borrow,
        };
        let is_pin_self = matches!(
            dyn_self_kind,
            DynSelfKind::PinRef | DynSelfKind::PinBox | DynSelfKind::PinRcArc
        );
        let self_param_ty = if is_pin_self && let Some(pin_gid) = self.sema.core_pin_gid() {
            let unit_mut_ref = self.sema.types.intern_ref(true, TY_UNIT);
            self.sema
                .instantiate_generic_type_mono(pin_gid, vec![MonoArg::Type(unit_mut_ref)], span)
                .unwrap_or(TY_USIZE)
        } else {
            TY_USIZE
        };
        let final_recv = match dyn_self_kind {
            DynSelfKind::Box if self.sema.box_inner_ty(raw_recv.ty).is_some() => raw_recv.clone(),
            DynSelfKind::RcArc if self.sema.rc_inner_ty(raw_recv.ty).is_some() => raw_recv.clone(),
            DynSelfKind::PinBox
                if self
                    .sema
                    .pin_inner_ty(raw_recv.ty)
                    .is_some_and(|i| self.sema.box_inner_ty(i).is_some()) =>
            {
                raw_recv.clone()
            }
            DynSelfKind::PinRcArc
                if self
                    .sema
                    .pin_inner_ty(raw_recv.ty)
                    .is_some_and(|i| self.sema.rc_inner_ty(i).is_some()) =>
            {
                raw_recv.clone()
            }
            _ => dyn_recv,
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::DynMethodCall {
                receiver: Box::new(final_recv),
                slot: slot_idx,
                args: hargs,
                self_param_ty,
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
        if !super_slots
            .iter()
            .zip(sub_slots.iter())
            .all(|((ta, na, _), (tb, nb, _))| ta == tb && na == nb)
        {
            return false;
        }
        if let TypeKind::DynTrait(tdt) = self.sema.types.get(super_dyn)
            && tdt.fn_sig.is_none()
            && tdt.trait_id < self.sema.traits.len()
            && !self
                .sema
                .dyn_vtable_upcast_supertraits(TraitId(tdt.trait_id as u32))
                .is_empty()
        {
            return false;
        }
        true
    }

    pub(super) fn try_build_dyn_upcast(
        &self,
        expr: HirExpr,
        sub_dyn: TypeId,
        super_dyn: TypeId,
        target_ty: TypeId,
        span: Span,
    ) -> Option<HirExpr> {
        let (TypeKind::DynTrait(sdt), TypeKind::DynTrait(tdt)) = (
            self.sema.types.get(sub_dyn).clone(),
            self.sema.types.get(super_dyn).clone(),
        ) else {
            return None;
        };
        if sdt.fn_sig.is_some() || tdt.fn_sig.is_some() {
            return None;
        }
        if sdt.trait_id == tdt.trait_id {
            return Some(HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(expr),
                },
                ty: target_ty,
                span,
            });
        }
        let is_super = sdt.trait_id < self.sema.traits.len()
            && tdt.trait_id < self.sema.traits.len()
            && self
                .sema
                .collect_supertraits(TraitId(sdt.trait_id as u32))
                .contains(&TraitId(tdt.trait_id as u32));
        let is_marker_pair = sdt.trait_id < self.sema.traits.len()
            && tdt.trait_id < self.sema.traits.len()
            && self.sema.traits[sdt.trait_id].decl.items.is_empty()
            && self.sema.traits[tdt.trait_id].decl.items.is_empty()
            && matches!(
                self.sema.traits[sdt.trait_id].decl.name.as_str(),
                "Send" | "Sync" | "Unpin"
            )
            && matches!(
                self.sema.traits[tdt.trait_id].decl.name.as_str(),
                "Send" | "Sync" | "Unpin"
            );
        if !is_super && !is_marker_pair {
            return None;
        }
        if self.can_upcast_dyn_prefix(sub_dyn, super_dyn) {
            return Some(HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(expr),
                },
                ty: target_ty,
                span,
            });
        }
        let vtable_slot = self.sema.dyn_upcast_vtable_slot(sub_dyn, super_dyn)?;
        Some(HirExpr {
            kind: HirExprKind::DynUpcast {
                expr: Box::new(expr),
                vtable_slot,
            },
            ty: target_ty,
            span,
        })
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
                | "checked_div_euclid"
                | "checked_rem_euclid"
                | "ilog2"
                | "ilog10"
                | "to_string"
        ) {
            return None;
        }
        let has_method = |this: &mut Self, t: TypeId| -> bool {
            this.sema.get_inherent_method(t, method).is_some()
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
        if arr_len.is_none()
            && let ExprKind::MethodCall {
                receiver: slice_recv,
                method: slice_m,
                args: slice_args,
                ty_args: slice_targs,
            } = &inner_arg.kind
            && matches!(slice_m.as_str(), "as_slice" | "as_mut_slice")
            && slice_args.is_empty()
            && slice_targs.is_empty()
            && let TypeExprKind::Path { segs, args } = &inner_pte.kind
            && segs.len() == 1
            && args.is_empty()
        {
            let is_untyped_int_seq = match &slice_recv.kind {
                ExprKind::Array(es) => es.is_empty() || es.iter().all(is_untyped_int_expr),
                ExprKind::ArrayRepeat { value, .. } => is_untyped_int_expr(value),
                ExprKind::Block { block, .. } => {
                    if block
                        .tail
                        .as_deref()
                        .is_some_and(|t| super::is_var_path(t, "__vec_buf"))
                    {
                        fn block_has_untyped_vec_val(stmts: &[Stmt]) -> bool {
                            stmts.iter().any(|st| match &st.kind {
                                StmtKind::Let {
                                    pat:
                                        Pat {
                                            kind: PatKind::Ident { name, .. },
                                            ..
                                        },
                                    ty: None,
                                    init: Some(ie),
                                    ..
                                } => name == "__vec_val" && is_untyped_int_expr(ie),
                                StmtKind::Expr { expr, .. } => match &expr.kind {
                                    ExprKind::If { then_blk, .. } => {
                                        block_has_untyped_vec_val(&then_blk.stmts)
                                    }
                                    _ => false,
                                },
                                _ => false,
                            })
                        }
                        block_has_untyped_vec_val(&block.stmts)
                    } else if block.tail.as_deref().is_some_and(|t| {
                        super::is_var_path(t, "__vec_lit") || super::is_var_path(t, "__v")
                    }) {
                        block.stmts.iter().all(|st| match &st.kind {
                            StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind:
                                            ExprKind::MethodCall {
                                                method,
                                                args: pargs,
                                                ..
                                            },
                                        ..
                                    },
                                ..
                            } if method == "push" && pargs.len() == 1 => {
                                is_untyped_int_expr(&pargs[0])
                            }
                            _ => true,
                        })
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if is_untyped_int_seq {
                let pname = &segs[0];
                let is_mut_slice = slice_m == "as_mut_slice";
                let sl_u8 = self.sema.types.intern_slice(TY_U8);
                let cand_u8 = self.sema.types.intern_ref(is_mut_slice, sl_u8);
                let sl_i32 = self.sema.types.intern_slice(TY_I32);
                let cand_i32 = self.sema.types.intern_ref(is_mut_slice, sl_i32);
                let mut bound_paths: Vec<&[String]> = Vec::new();
                for gp in generics {
                    if let GenericParam::Type {
                        name, trait_bounds, ..
                    } = gp
                        && name == pname
                    {
                        for tp in trait_bounds {
                            bound_paths.push(tp.as_slice());
                        }
                    }
                }
                for (lhs_te, tpath, _) in where_trait_bounds {
                    if let TypeExprKind::Path {
                        segs: lsegs,
                        args: largs,
                    } = &lhs_te.kind
                        && lsegs.len() == 1
                        && largs.is_empty()
                        && &lsegs[0] == pname
                    {
                        bound_paths.push(tpath.as_slice());
                    }
                }
                for tp in bound_paths {
                    if let Some(btid) = self.sema.resolve_trait_path(tp, tpl_mod)
                        && self.sema.type_implements_trait(cand_u8, btid)
                        && !self.sema.type_implements_trait(cand_i32, btid)
                    {
                        let res = if is_ref {
                            self.sema.types.intern_ref(is_mut, cand_u8)
                        } else {
                            cand_u8
                        };
                        return Some(res);
                    }
                }
            }
        }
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
                                | "Into"
                        )
                        && let Some(GenericArg::Type(target_te)) = targs.first()
                        && let Some(target_ty) = self.try_resolve_under(
                            target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        if self.sema.types.is_int(target_ty) {
                            inner_ty = Some(target_ty);
                            break;
                        }
                        if last == "Into"
                            && let TypeKind::Enum(et) = self.sema.types.get(target_ty)
                            && let Some(sv) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Some" && v.fields.len() == 1)
                            && self.sema.types.is_int(sv.fields[0].ty)
                        {
                            inner_ty = Some(sv.fields[0].ty);
                            break;
                        }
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
                        "Sized"
                            | "?Sized"
                            | "Copy"
                            | "Clone"
                            | "Send"
                            | "Sync"
                            | "Unpin"
                            | "Eq"
                            | "PartialEq"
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

    pub(super) fn reverse_infer_assoc_ty_target(
        &mut self,
        trait_id: TraitId,
        assoc_name: &str,
        concrete_assoc: TypeId,
        depth: usize,
    ) -> Option<TypeId> {
        if depth > 6 {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let t_impls = self.sema.trait_impls_by_trait.get(&trait_id)?.clone();
        let mut unique_match: Option<TypeId> = None;
        for &idx in &t_impls {
            let imp_ref = &self.sema.trait_impls[idx];
            if !imp_ref.block.generics.is_empty() {
                continue;
            }
            let imp_mod = imp_ref.mod_id;
            let block = alloc::rc::Rc::clone(&imp_ref.block);
            let Some(rhs_te) = block.items.iter().find_map(|it| match &it.kind {
                ItemKind::TypeAlias { name, ty, .. } if name == assoc_name => Some(ty),
                _ => None,
            }) else {
                continue;
            };
            let Ok(target_ty) = self.sema.resolve_type(&block.target, imp_mod, None) else {
                continue;
            };
            if self
                .sema
                .resolve_type(rhs_te, imp_mod, Some(target_ty))
                .ok()
                == Some(concrete_assoc)
            {
                if unique_match.is_some_and(|u| u != target_ty) {
                    return None;
                }
                unique_match = Some(target_ty);
            }
        }
        if unique_match.is_some() {
            return unique_match;
        }
        for &idx in &t_impls {
            let imp_ref = &self.sema.trait_impls[idx];
            if imp_ref.block.generics.is_empty() {
                continue;
            }
            let imp_mod = imp_ref.mod_id;
            let block = alloc::rc::Rc::clone(&imp_ref.block);
            let Some(rhs_te) = block.items.iter().find_map(|it| match &it.kind {
                ItemKind::TypeAlias { name, ty, .. } if name == assoc_name => Some(ty),
                _ => None,
            }) else {
                continue;
            };
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let mut assoc_pairs: Vec<(String, TypeId)> = Vec::new();
            #[allow(clippy::too_many_arguments)]
            fn collect_assoc_pairs(
                this: &mut BodyChecker<'_>,
                pat: &TypeExpr,
                conc: TypeId,
                generics: &[GenericParam],
                inf_t: &mut BTreeMap<String, TypeId>,
                inf_c: &mut BTreeMap<String, (i128, TypeId)>,
                assoc_name: &str,
                pairs: &mut Vec<(String, TypeId)>,
                imp_mod: usize,
            ) -> bool {
                let (eff_mod, eff_pat) = this.expand_type_alias_for_unify(imp_mod, pat.clone());
                match &eff_pat.kind {
                    TypeExprKind::Path { segs, args } => {
                        if segs.len() == 2
                            && segs[1] == assoc_name
                            && generics
                                .iter()
                                .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
                        {
                            pairs.push((segs[0].clone(), conc));
                            return true;
                        }
                        if segs.len() == 1
                            && args.is_empty()
                            && generics
                                .iter()
                                .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
                        {
                            inf_t.entry(segs[0].clone()).or_insert(conc);
                            return true;
                        }
                        if let Some((cgid, cmargs)) = this.sema.mono_type_origin.get(&conc).cloned()
                            && let Some(pgid) = this.sema.resolve_generic_type_path(segs, eff_mod)
                            && this.sema.unwrap_generic_type_alias(pgid)
                                == this.sema.unwrap_generic_type_alias(cgid)
                            && args.len() <= cmargs.len()
                        {
                            for (ga, ma) in args.iter().zip(cmargs.iter()) {
                                match (ga, ma) {
                                    (GenericArg::Type(ate), MonoArg::Type(cty)) => {
                                        if !collect_assoc_pairs(
                                            this, ate, *cty, generics, inf_t, inf_c, assoc_name,
                                            pairs, eff_mod,
                                        ) {
                                            return false;
                                        }
                                    }
                                    (GenericArg::Const(_), MonoArg::Const(_)) => {
                                        this.sema.unify_type_expr(
                                            &eff_pat, conc, generics, inf_t, inf_c, eff_mod, None,
                                        );
                                    }
                                    _ => return false,
                                }
                            }
                            return true;
                        }
                        this.sema.resolve_type(&eff_pat, eff_mod, None).ok() == Some(conc)
                    }
                    TypeExprKind::Tuple(pes) => {
                        let TypeKind::Tuple(ctys) = this.sema.types.get(conc).clone() else {
                            return false;
                        };
                        if pes.len() != ctys.elems.len() {
                            return false;
                        }
                        pes.iter().zip(ctys.elems.iter()).all(|(pe, &ct)| {
                            collect_assoc_pairs(
                                this, pe, ct, generics, inf_t, inf_c, assoc_name, pairs, eff_mod,
                            )
                        })
                    }
                    TypeExprKind::Ref {
                        mutable: pm,
                        inner: pi,
                    } => {
                        let TypeKind::Ref {
                            mutable: cm,
                            inner: ci,
                        } = *this.sema.types.get(conc)
                        else {
                            return false;
                        };
                        *pm == cm
                            && collect_assoc_pairs(
                                this, pi, ci, generics, inf_t, inf_c, assoc_name, pairs, eff_mod,
                            )
                    }
                    TypeExprKind::Slice(pe) => {
                        let TypeKind::Slice(ce) = *this.sema.types.get(conc) else {
                            return false;
                        };
                        collect_assoc_pairs(
                            this, pe, ce, generics, inf_t, inf_c, assoc_name, pairs, eff_mod,
                        )
                    }
                    _ => false,
                }
            }
            if !collect_assoc_pairs(
                self,
                rhs_te,
                concrete_assoc,
                &block.generics,
                &mut inf_t,
                &mut inf_c,
                assoc_name,
                &mut assoc_pairs,
                imp_mod,
            ) {
                continue;
            }
            let mut ok = true;
            for (gp_name, sub_conc) in assoc_pairs {
                if let Some(sub_target) =
                    self.reverse_infer_assoc_ty_target(trait_id, assoc_name, sub_conc, depth + 1)
                {
                    inf_t.insert(gp_name, sub_target);
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let all_bound = block.generics.iter().all(|gp| match gp {
                GenericParam::Type { name, .. } => inf_t.contains_key(name),
                GenericParam::Const { name, .. } => inf_c.contains_key(name),
            });
            if !all_bound {
                continue;
            }
            let saved = core::mem::take(&mut self.sema.subst_stack);
            self.sema.subst_stack.push(SubstEnv {
                types: inf_t,
                consts: inf_c,
                ..SubstEnv::default()
            });
            let resolved = self.sema.resolve_type(&block.target, imp_mod, None).ok();
            self.sema.subst_stack = saved;
            if let Some(t) = resolved {
                if unique_match.is_some_and(|u| u != t) {
                    return None;
                }
                unique_match = Some(t);
            }
        }
        unique_match
    }

    pub(super) fn propagate_trait_bound_args(
        &mut self,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
    ) {
        for _pass in 0..4 {
            let pass_before = inf_types.len() + inf_consts.len();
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
                    if let Some(actual) =
                        self.sema.resolve_assoc_type(bound_ty, req_tid, assoc_name)
                    {
                        self.sema.unify_type_expr(
                            assoc_te, actual, generics, inf_types, inf_consts, tpl_mod, None,
                        );
                    }
                }
                for (bpath, bargs) in trait_bound_args {
                    if bpath.last().map(String::as_str) == Some("Borrow")
                        && bargs.len() == 1
                        && let GenericArg::Type(bte) = &bargs[0]
                    {
                        if let TypeExprKind::Path { segs, .. } = &bte.kind
                            && segs.len() == 2
                            && !inf_types.contains_key(&segs[0])
                            && let Some(GenericParam::Type {
                                trait_bounds: tbounds,
                                ..
                            }) = generics.iter().find(|g| {
                                matches!(g, GenericParam::Type { name: gn, .. } if gn == &segs[0])
                            })
                        {
                            let mut cands = vec![bound_ty];
                            if let Some(inner) = self.sema.types.deref_inner(bound_ty) {
                                cands.push(inner);
                            }
                            if self.sema.is_string_ty(bound_ty) {
                                cands.push(TY_STR);
                            } else if let Some(ve) = self.sema.vec_elem_ty(bound_ty) {
                                cands.push(self.sema.types.intern_slice(ve));
                            }
                            'rev_assoc: for tb in tbounds {
                                let Some(rtid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                                    continue;
                                };
                                for &cty in &cands {
                                    if let Some(inferred) = self.reverse_infer_assoc_ty_target(
                                        rtid, &segs[1], cty, 0,
                                    ) {
                                        inf_types.insert(segs[0].clone(), inferred);
                                        break 'rev_assoc;
                                    }
                                }
                            }
                        }
                        continue;
                    }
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
                        if inf_types.len() + inf_consts.len() == before
                            && let TypeExprKind::Path { segs, args: pargs } = &bte.kind
                            && segs.last().map(String::as_str) == Some("Cow")
                            && pargs.len() == 1
                            && let GenericArg::Type(inner_te) = &pargs[0]
                        {
                            let derefed = self.sema.types.deref_inner(bound_ty).unwrap_or(bound_ty);
                            let borrowed_ty = if self.sema.is_string_ty(derefed) {
                                TY_STR
                            } else if let Some(ve) = self.sema.vec_elem_ty(derefed) {
                                self.sema.types.intern_slice(ve)
                            } else {
                                derefed
                            };
                            self.sema.unify_type_expr(
                                inner_te,
                                borrowed_ty,
                                generics,
                                inf_types,
                                inf_consts,
                                tpl_mod,
                                None,
                            );
                        }
                        if inf_types.len() + inf_consts.len() == before
                            && let TypeExprKind::Path { segs, args: pargs } = &bte.kind
                            && segs.last().map(String::as_str) == Some("Vec")
                            && pargs.len() == 1
                            && let GenericArg::Type(inner_te) = &pargs[0]
                        {
                            let derefed = self.sema.types.deref_inner(bound_ty).unwrap_or(bound_ty);
                            let elem_ty = match self.sema.types.get(derefed) {
                                TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                                _ => self.sema.vec_elem_ty(derefed),
                            };
                            if let Some(et) = elem_ty {
                                self.sema.unify_type_expr(
                                    inner_te, et, generics, inf_types, inf_consts, tpl_mod, None,
                                );
                            }
                        }
                        continue;
                    }
                    let Some(tid) = self.sema.resolve_trait_path(bpath, tpl_mod) else {
                        continue;
                    };
                    if let Some(thints) = self.ty_trait_bound_hints.get(&bound_ty).cloned() {
                        for (htid, hargs) in &thints {
                            if *htid != tid || hargs.len() != bargs.len() {
                                continue;
                            }
                            let compat = bargs.iter().zip(hargs.iter()).all(|(ga, &ht)| {
                                let GenericArg::Type(te) = ga else {
                                    return true;
                                };
                                match self.try_resolve_under(
                                    te, tpl_mod, None, None, inf_types, inf_consts,
                                ) {
                                    Some(rt) => rt == ht,
                                    None => true,
                                }
                            });
                            if compat {
                                for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                                    if let GenericArg::Type(te) = ga {
                                        self.sema.unify_type_expr(
                                            te, ht, generics, inf_types, inf_consts, tpl_mod, None,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if Some(tid) == self.sema.core_trait_id("cmp", "PartialEq")
                        || Some(tid) == self.sema.core_trait_id("cmp", "PartialOrd")
                    {
                        continue;
                    }
                    self.sema.sync_trait_impl_index();
                    let mut cand_tys = vec![bound_ty];
                    if let Some(inner) = self.sema.types.deref_inner(bound_ty) {
                        cand_tys.push(inner);
                    }
                    'cand: for cand_ty in cand_tys {
                        let t_impls = self.sema.collect_trait_impl_candidates(tid, cand_ty);
                        for &idx in &t_impls {
                            let imp_ref = &self.sema.trait_impls[idx];
                            let Some((_, ref imp_targs)) = imp_ref.block.trait_path else {
                                continue;
                            };
                            if imp_targs.len() != bargs.len() {
                                continue;
                            }
                            let imp_mod = imp_ref.mod_id;
                            let block = alloc::rc::Rc::clone(&imp_ref.block);
                            let Some((_, ref imp_targs)) = block.trait_path else {
                                continue;
                            };
                            let Some(subst) = self.sema.match_impl_target(
                                &block.generics,
                                &block.target,
                                cand_ty,
                                imp_mod,
                            ) else {
                                continue;
                            };
                            let fn_arity_ok = block.generics.iter().all(|gp| {
                                if let GenericParam::Type {
                                    name: gname,
                                    fn_bound: Some(fb),
                                    ..
                                } = gp
                                    && let Some(&gty) = subst.types.get(gname)
                                {
                                    let fn_inner = self
                                        .sema
                                        .box_inner_ty(gty)
                                        .or_else(|| self.sema.rc_inner_ty(gty))
                                        .or_else(|| self.sema.types.deref_inner(gty))
                                        .unwrap_or(gty);
                                    let actual_len = self
                                        .sema
                                        .closures
                                        .get(&gty)
                                        .or_else(|| self.sema.closures.get(&fn_inner))
                                        .map(|ci| ci.params.len())
                                        .or_else(|| match self.sema.types.get(gty) {
                                            TypeKind::FnPtr(fp) => Some(fp.params.len()),
                                            TypeKind::DynTrait(dt) => {
                                                dt.fn_sig.as_ref().map(|(ps, _)| ps.len())
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| match self.sema.types.get(fn_inner) {
                                            TypeKind::FnPtr(fp) => Some(fp.params.len()),
                                            TypeKind::DynTrait(dt) => {
                                                dt.fn_sig.as_ref().map(|(ps, _)| ps.len())
                                            }
                                            _ => None,
                                        });
                                    actual_len.is_some_and(|n| n == fb.params.len())
                                } else {
                                    true
                                }
                            });
                            if !fn_arity_ok {
                                continue;
                            }
                            let copy_ok =
                                block.generics.iter().all(|gp| {
                                    if let GenericParam::Type {
                                        name: gname,
                                        trait_bounds,
                                        ..
                                    } = gp
                                        && trait_bounds
                                            .iter()
                                            .any(|bp| bp.last().map(String::as_str) == Some("Copy"))
                                        && let Some(&gty) = subst.types.get(gname)
                                    {
                                        !self.sema.type_is_non_copy_for_capture(gty)
                                    } else {
                                        true
                                    }
                                }) && block.where_trait_bounds.iter().all(|(lhs_te, bp, _)| {
                                    if bp.last().map(String::as_str) == Some("Copy")
                                        && let TypeExprKind::Path { segs, args } = &lhs_te.kind
                                        && segs.len() == 1
                                        && args.is_empty()
                                        && let Some(&gty) = subst.types.get(&segs[0])
                                    {
                                        !self.sema.type_is_non_copy_for_capture(gty)
                                    } else {
                                        true
                                    }
                                });
                            if !copy_ok {
                                continue;
                            }
                            let is_blanket = matches!(
                                &block.target.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1
                                        && args.is_empty()
                                        && block.generics.iter().any(|g| {
                                            matches!(g, GenericParam::Type { name, .. } if name == &segs[0])
                                        })
                            );
                            if is_blanket
                                && !self.sema.satisfies_subst_bounds(
                                    &subst,
                                    &block.generics,
                                    imp_mod,
                                    1,
                                )
                            {
                                continue;
                            }
                            self.sema.push_subst(subst);
                            let mut resolved_imp_args = Vec::with_capacity(imp_targs.len());
                            for ia in imp_targs {
                                if let GenericArg::Type(ite) = ia {
                                    resolved_imp_args.push(
                                        self.sema.resolve_type(ite, imp_mod, Some(cand_ty)).ok(),
                                    );
                                } else {
                                    resolved_imp_args.push(None);
                                }
                            }
                            self.sema.pop_subst();
                            if resolved_imp_args.iter().any(Option::is_some) {
                                let compat =
                                    bargs.iter().zip(resolved_imp_args.iter()).all(|(ga, ria)| {
                                        let (GenericArg::Type(te), Some(ct)) = (ga, *ria) else {
                                            return true;
                                        };
                                        match self.try_resolve_under(
                                            te, tpl_mod, None, None, inf_types, inf_consts,
                                        ) {
                                            Some(rt) => rt == ct,
                                            None => true,
                                        }
                                    });
                                if !compat {
                                    continue;
                                }
                                let before_u = inf_types.len() + inf_consts.len();
                                for (ba, ria) in bargs.iter().zip(resolved_imp_args.iter()) {
                                    if let (GenericArg::Type(bte), Some(ct)) = (ba, *ria) {
                                        self.sema.unify_type_expr(
                                            bte, ct, generics, inf_types, inf_consts, tpl_mod, None,
                                        );
                                    }
                                }
                                if inf_types.len() + inf_consts.len() > before_u {
                                    break 'cand;
                                }
                            }
                        }
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == pass_before {
                break;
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
        ty_args_len: usize,
        args: &[Expr],
        expected: Option<TypeId>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        fn has_self_assoc(te: &TypeExpr) -> bool {
            match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    (segs.len() == 2 && segs[0] == "Self" && args.is_empty())
                        || args.iter().any(|ga| match ga {
                            GenericArg::Type(t) => has_self_assoc(t),
                            _ => false,
                        })
                }
                TypeExprKind::Ref { inner, .. }
                | TypeExprKind::Ptr { inner, .. }
                | TypeExprKind::Slice(inner)
                | TypeExprKind::Array(inner, _) => has_self_assoc(inner),
                TypeExprKind::Tuple(es) => es.iter().any(has_self_assoc),
                _ => false,
            }
        }
        fn expand_self_assoc(
            te: &TypeExpr,
            imp: &crate::rust::sema::generics::TraitImplTemplate,
            depth: usize,
        ) -> TypeExpr {
            if depth > 4 || !has_self_assoc(te) {
                return te.clone();
            }
            match &te.kind {
                TypeExprKind::Path { segs, args }
                    if segs.len() == 2 && segs[0] == "Self" && args.is_empty() =>
                {
                    if let Some(rhs) = imp.block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::TypeAlias { name, ty, .. } if name == &segs[1] => Some(ty),
                        _ => None,
                    }) {
                        expand_self_assoc(rhs, imp, depth + 1)
                    } else {
                        te.clone()
                    }
                }
                TypeExprKind::Path { segs, args } => TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: segs.clone(),
                        args: args
                            .iter()
                            .map(|ga| match ga {
                                GenericArg::Type(t) => {
                                    GenericArg::Type(expand_self_assoc(t, imp, depth + 1))
                                }
                                other => other.clone(),
                            })
                            .collect(),
                    },
                    span: te.span,
                },
                TypeExprKind::Ref { mutable, inner } => TypeExpr {
                    kind: TypeExprKind::Ref {
                        mutable: *mutable,
                        inner: Box::new(expand_self_assoc(inner, imp, depth + 1)),
                    },
                    span: te.span,
                },
                TypeExprKind::Ptr { mutable, inner } => TypeExpr {
                    kind: TypeExprKind::Ptr {
                        mutable: *mutable,
                        inner: Box::new(expand_self_assoc(inner, imp, depth + 1)),
                    },
                    span: te.span,
                },
                TypeExprKind::Slice(inner) => TypeExpr {
                    kind: TypeExprKind::Slice(Box::new(expand_self_assoc(inner, imp, depth + 1))),
                    span: te.span,
                },
                TypeExprKind::Array(inner, len) => TypeExpr {
                    kind: TypeExprKind::Array(
                        Box::new(expand_self_assoc(inner, imp, depth + 1)),
                        len.clone(),
                    ),
                    span: te.span,
                },
                TypeExprKind::Tuple(es) => TypeExpr {
                    kind: TypeExprKind::Tuple(
                        es.iter()
                            .map(|e| expand_self_assoc(e, imp, depth + 1))
                            .collect(),
                    ),
                    span: te.span,
                },
                _ => te.clone(),
            }
        }
        self.sema.sync_trait_impl_index();
        let concrete_idxs: Vec<usize> = self
            .sema
            .trait_impl_concrete_methods
            .get(&(self_ty, String::from(method)))
            .cloned()
            .unwrap_or_default();
        let arg_tys: Vec<Option<TypeId>> =
            args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
        let arg_gids: Vec<Option<GenericTypeId>> = args
            .iter()
            .zip(arg_tys.iter())
            .map(|(a, aty)| {
                if aty.is_some() {
                    return None;
                }
                match &a.kind {
                    ExprKind::StructLit { path, .. } => self
                        .sema
                        .resolve_generic_type_path(path, self.mod_id)
                        .or_else(|| {
                            self.sema
                                .resolve_generic_enum_variant_path(path, self.mod_id)
                                .map(|(g, _)| g)
                        })
                        .map(|g| self.unwrap_generic_type_alias(g)),
                    _ => None,
                }
            })
            .collect();
        if arg_tys.iter().all(Option::is_none)
            && arg_gids.iter().all(Option::is_none)
            && expected.is_none()
            && ty_args_len == 0
            && concrete_idxs.len() <= 1
        {
            return None;
        }
        let mkey = String::from(method);
        let (b0_idxs, blanket_idxs) = self
            .sema
            .trait_impl_method_index
            .get(method)
            .map(|(b0, _, b2)| (b0.clone(), b2.clone()))
            .unwrap_or_default();
        let mut generic_idxs = Vec::new();
        if let Some(v) = self.sema.trait_impl_method_by_head.get(&(
            mkey.clone(),
            crate::rust::sema::ImplTargetHead::Concrete(self_ty),
        )) {
            generic_idxs.extend_from_slice(v);
        }
        if let Some(sh) = self.sema.secondary_head_for_ty(self_ty)
            && let Some(v) = self.sema.trait_impl_method_by_head.get(&(mkey.clone(), sh))
        {
            generic_idxs.extend_from_slice(v);
        }
        if let Some(v) = self
            .sema
            .trait_impl_method_by_head
            .get(&(mkey, crate::rust::sema::ImplTargetHead::Unresolved))
        {
            generic_idxs.extend_from_slice(v);
        }
        let mut in_scope_tids: Vec<TraitId> = self.sema.modules[self.mod_id]
            .traits
            .values()
            .copied()
            .filter(|&tid| {
                self.sema.traits[tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .any(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(f) if f.name == method && f.generics.len() >= ty_args_len
                        )
                    })
            })
            .collect();
        if let Some(itid) = self.impl_trait_id {
            for tid in self.sema.collect_supertraits(itid) {
                if self.sema.traits[tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .any(|it| {
                        matches!(
                            it,
                            TraitItem::Fn(f) if f.name == method && f.generics.len() >= ty_args_len
                        )
                    })
                    && !in_scope_tids.contains(&tid)
                {
                    in_scope_tids.push(tid);
                }
            }
        }
        let all_idxs: Vec<usize> = concrete_idxs
            .into_iter()
            .chain(b0_idxs)
            .chain(generic_idxs)
            .chain(blanket_idxs)
            .collect();
        let multi_cand = all_idxs.len() > 1;
        let passes: [bool; 2] = if in_scope_tids.is_empty() {
            [false, false]
        } else {
            [true, false]
        };
        for (pass_i, restrict_in_scope) in passes.into_iter().enumerate() {
            if pass_i == 1 && in_scope_tids.is_empty() {
                break;
            }
            for &idx in &all_idxs {
                let imp_ref = &self.sema.trait_impls[idx];
                if restrict_in_scope
                    && imp_ref
                        .trait_id
                        .is_none_or(|tid| !in_scope_tids.contains(&tid))
                {
                    continue;
                }
                let Some((_, ref imp_targs)) = imp_ref.block.trait_path else {
                    continue;
                };
                let is_concrete_self = imp_ref.resolved_target == Some(self_ty);
                if ty_args_len == 0
                    && (!is_concrete_self || !multi_cand)
                    && (imp_targs.is_empty() || imp_ref.block.generics.is_empty())
                {
                    continue;
                }
                if imp_ref.resolved_target.is_some_and(|rt| rt != self_ty) {
                    continue;
                }
                if self.sema.is_string_ty(self_ty)
                    && imp_ref
                        .trait_id
                        .is_none_or(|tid| !in_scope_tids.contains(&tid))
                {
                    continue;
                }
                let Some(tid) = imp_ref.trait_id else {
                    continue;
                };
                let imp = self.sema.trait_impls[idx].clone();
                let Some((fdecl, _, fn_mod, _)) =
                    self.sema.lookup_trait_impl_or_default_method(&imp, method)
                else {
                    continue;
                };
                if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
                    continue;
                }
                if fdecl.params.len() != args.len() + 1 || fdecl.generics.len() < ty_args_len {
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
                        if has_self_assoc(pte) {
                            let exp_pte = expand_self_assoc(pte, &imp, 0);
                            self.sema.unify_type_expr(
                                &exp_pte,
                                aty,
                                &all_gens,
                                &mut inf_types,
                                &mut inf_consts,
                                imp.mod_id,
                                Some(self_ty),
                            );
                        } else {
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
                }
                if fdecl.ret.is_none()
                    && expected.is_some_and(|exp| exp != TY_UNIT && exp != TY_NEVER)
                {
                    continue;
                }
                if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected) {
                    if has_self_assoc(ret_te) {
                        let exp_ret = expand_self_assoc(ret_te, &imp, 0);
                        self.sema.unify_type_expr(
                            &exp_ret,
                            exp,
                            &all_gens,
                            &mut inf_types,
                            &mut inf_consts,
                            imp.mod_id,
                            Some(self_ty),
                        );
                    } else {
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
                }
                self.propagate_trait_bound_args(&all_gens, &mut inf_types, &mut inf_consts, fn_mod);
                let mut params_match = true;
                let mut matched_by_arg_gid = false;
                for ((p, aty_opt), agid_opt) in fdecl
                    .params
                    .iter()
                    .skip(1)
                    .zip(arg_tys.iter())
                    .zip(arg_gids.iter())
                {
                    if let (FnParam::Typed { ty: pte, .. }, None, Some(agid)) =
                        (p, *aty_opt, *agid_opt)
                    {
                        let pte_eff = if has_self_assoc(pte) {
                            expand_self_assoc(pte, &imp, 0)
                        } else {
                            pte.clone()
                        };
                        let p_mod = if has_self_assoc(pte) {
                            imp.mod_id
                        } else {
                            fn_mod
                        };
                        let resolved_p = self.try_resolve_under(
                            &pte_eff,
                            p_mod,
                            Some(self_ty),
                            None,
                            &inf_types,
                            &inf_consts,
                        );
                        if let Some(rpty) = resolved_p {
                            let pgid = self
                                .sema
                                .mono_type_origin
                                .get(&rpty)
                                .map(|(g, _)| self.unwrap_generic_type_alias(*g));
                            if pgid != Some(agid) {
                                params_match = false;
                                break;
                            }
                            matched_by_arg_gid = true;
                        } else if let TypeExprKind::Path { segs, args: pa } = &pte_eff.kind {
                            let is_bare_gp = segs.len() == 1
                                && pa.is_empty()
                                && all_gens.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                                });
                            if !is_bare_gp {
                                if let Some(pgid) = self
                                    .sema
                                    .resolve_generic_type_path(segs, p_mod)
                                    .map(|g| self.unwrap_generic_type_alias(g))
                                {
                                    if pgid != agid {
                                        params_match = false;
                                        break;
                                    }
                                    matched_by_arg_gid = true;
                                } else {
                                    params_match = false;
                                    break;
                                }
                            }
                        }
                        continue;
                    }
                    if let (FnParam::Typed { ty: pte, .. }, Some(aty)) = (p, *aty_opt) {
                        let resolved_p = if has_self_assoc(pte) {
                            let exp_pte = expand_self_assoc(pte, &imp, 0);
                            self.try_resolve_under(
                                &exp_pte,
                                imp.mod_id,
                                Some(self_ty),
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        } else {
                            self.try_resolve_under(
                                pte,
                                fn_mod,
                                Some(self_ty),
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        };
                        if let Some(rpty) = resolved_p
                            && rpty != aty
                        {
                            let ref_compat =
                                match (self.sema.types.get(rpty), self.sema.types.get(aty)) {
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
                                                    (
                                                        self.sema.types.get(*pi),
                                                        self.sema.types.get(*ai)
                                                    ),
                                                    (
                                                        TypeKind::Slice(pe),
                                                        TypeKind::Array { elem: ae, .. }
                                                    ) if pe == ae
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
                }
                if !params_match {
                    continue;
                }
                if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected) {
                    let resolved_r = if has_self_assoc(ret_te) {
                        let exp_ret = expand_self_assoc(ret_te, &imp, 0);
                        self.try_resolve_under(
                            &exp_ret,
                            imp.mod_id,
                            Some(self_ty),
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    } else {
                        self.try_resolve_under(
                            ret_te,
                            fn_mod,
                            Some(self_ty),
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    };
                    if let Some(rrty) = resolved_r
                        && rrty != exp
                    {
                        continue;
                    }
                }
                let mut trait_arg_tys = Vec::new();
                let mut ok = true;
                if let Some((_, ref targs)) = imp.block.trait_path {
                    let saved_subst = core::mem::take(&mut self.sema.subst_stack);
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
                    self.sema.subst_stack = saved_subst;
                }
                if !ok && matched_by_arg_gid {
                    if let Some((fdecl, fattrs, fn_mod, fn_file)) =
                        self.sema.lookup_trait_impl_or_default_method(&imp, method)
                    {
                        return Some((idx, SubstEnv::default(), fdecl, fattrs, fn_mod, fn_file));
                    }
                    continue;
                }
                if !ok
                    || (ty_args_len == 0
                        && !(is_concrete_self && multi_cand)
                        && trait_arg_tys.is_empty())
                {
                    continue;
                }
                if is_concrete_self && multi_cand && trait_arg_tys.is_empty() {
                    if let Some((fdecl, fattrs, fn_mod, fn_file)) =
                        self.sema.lookup_trait_impl_or_default_method(&imp, method)
                    {
                        return Some((idx, SubstEnv::default(), fdecl, fattrs, fn_mod, fn_file));
                    }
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
            if require_self_param {
                cand.filter(|c| matches!(c.2.params.first(), Some(FnParam::SelfParam { .. })))
            } else {
                cand
            }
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

    /// Propagate `Invariants<Alignment = ..., Validity = ...>` constraints from a method
    /// like `Ptr::as_ref` / `Ptr::as_mut` back onto a `Ptr<T, (A, Al, V)>` receiver produced
    /// by an unbound generic call such as `ptr.recall_validity()`.
    pub(super) fn infer_invariants_ptr_hint(
        &mut self,
        inner_ty: TypeId,
        method: &str,
        span: Span,
    ) -> Option<TypeId> {
        let (ptr_gid, margs) = self.sema.mono_type_origin.get(&inner_ty).cloned()?;
        if margs.len() != 2 {
            return None;
        }
        let MonoArg::Type(inv_ty) = margs[1] else {
            return None;
        };
        let TypeKind::Tuple(inv_tup) = self.sema.types.get(inv_ty).clone() else {
            return None;
        };
        if inv_tup.elems.len() != 3 {
            return None;
        }
        let mut req_validity: Option<TypeId> = None;
        let mut req_align: Option<TypeId> = None;
        let n_gi = self.sema.generic_impls.len();
        for gi in 0..n_gi {
            let imp_mod = self.sema.generic_impls[gi].mod_id;
            let has_method = self.sema.generic_impls[gi]
                .block
                .items
                .iter()
                .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method));
            if !has_method {
                continue;
            }
            let matches_gid = matches!(
                &self.sema.generic_impls[gi].block.target.kind,
                TypeExprKind::Path { segs, .. }
                    if self.sema.resolve_generic_type_path(segs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g)) == Some(ptr_gid)
            );
            if !matches_gid {
                continue;
            }
            let gens = self.sema.generic_impls[gi].block.generics.clone();
            for gp in &gens {
                if let GenericParam::Type { assoc_bounds, .. } = gp {
                    for (_, aname, ate) in assoc_bounds {
                        if aname == "Validity" && req_validity.is_none() {
                            req_validity = self.sema.resolve_type(ate, imp_mod, None).ok();
                        } else if aname == "Alignment" && req_align.is_none() {
                            req_align = self.sema.resolve_type(ate, imp_mod, None).ok();
                        }
                    }
                }
            }
            if req_validity.is_none() || req_align.is_none() {
                let w_assocs = self.sema.generic_impls[gi].block.where_assoc_bounds.clone();
                for (_, _, aname, ate) in &w_assocs {
                    if aname == "Validity" && req_validity.is_none() {
                        req_validity = self.sema.resolve_type(ate, imp_mod, None).ok();
                    } else if aname == "Alignment" && req_align.is_none() {
                        req_align = self.sema.resolve_type(ate, imp_mod, None).ok();
                    }
                }
            }
            if req_validity.is_none()
                && let TypeExprKind::Path { args: targs, .. } =
                    &self.sema.generic_impls[gi].block.target.kind
                && let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Tuple(tinv),
                    ..
                })) = targs.get(1).cloned()
                && tinv.len() == 3
            {
                req_align =
                    req_align.or_else(|| self.sema.resolve_type(&tinv[1], imp_mod, None).ok());
                req_validity = self.sema.resolve_type(&tinv[2], imp_mod, None).ok();
            }
            if req_validity.is_some() {
                break;
            }
        }
        let vty = req_validity?;
        let new_inv = self.sema.types.intern_tuple(vec![
            inv_tup.elems[0],
            req_align.unwrap_or(inv_tup.elems[1]),
            vty,
        ]);
        self.sema
            .instantiate_generic_type_mono(
                ptr_gid,
                vec![margs[0].clone(), MonoArg::Type(new_inv)],
                span,
            )
            .ok()
    }

    pub(super) fn unwrap_winnow_parser_err(&self, tid: TraitId, nom_e: TypeId) -> TypeId {
        let returns_presult = self.sema.traits[tid.0 as usize]
            .decl
            .items
            .iter()
            .any(|it| {
                matches!(
                    it,
                    TraitItem::Fn(fd)
                        if fd.name == "parse_next"
                            && matches!(
                                fd.ret.as_ref().map(|r| &r.kind),
                                Some(TypeExprKind::Path { segs, .. })
                                    if matches!(
                                        segs.last().map(String::as_str),
                                        Some("PResult" | "ModalResult")
                                    )
                            )
                )
            });
        if returns_presult
            && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&nom_e)
            && self.sema.generic_types[egid.0 as usize].name == "ErrMode"
            && emargs.len() == 1
            && let MonoArg::Type(inner_e) = emargs[0]
        {
            inner_e
        } else {
            nom_e
        }
    }

    pub(super) fn resolve_winnow_parser_output(
        &mut self,
        ty: TypeId,
        nom_i: TypeId,
        nom_e: TypeId,
        depth: usize,
    ) -> Option<TypeId> {
        if depth > 6 {
            return None;
        }
        let unwrap_result_ok = |types: &TypeTable, rty: TypeId| -> Option<TypeId> {
            let ok_ty = match types.get(rty) {
                TypeKind::Enum(et) => et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)?,
                _ => return None,
            };
            if let TypeKind::Tuple(tt) = types.get(ok_ty)
                && tt.elems.len() == 2
                && tt.elems[0] == nom_i
            {
                return Some(tt.elems[1]);
            }
            Some(ok_ty)
        };
        match self.sema.types.get(ty).clone() {
            TypeKind::FnPtr(fp) => return unwrap_result_ok(&self.sema.types, fp.ret),
            TypeKind::Char => return Some(TY_CHAR),
            TypeKind::Int(IntKind::U8) => return Some(TY_U8),
            TypeKind::Ref {
                mutable: false,
                inner,
            } if inner == TY_STR
                || matches!(
                    self.sema.types.get(inner),
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } if *e == TY_U8
                ) =>
            {
                return self.sema.resolve_assoc_type(nom_i, None, "Slice");
            }
            TypeKind::Tuple(tt) => {
                if tt.elems.is_empty() {
                    return Some(TY_UNIT);
                }
                let mut outs = Vec::with_capacity(tt.elems.len());
                for &el in &tt.elems {
                    outs.push(self.resolve_winnow_parser_output(el, nom_i, nom_e, depth + 1)?);
                }
                return Some(self.sema.types.intern_tuple(outs));
            }
            _ => {}
        }
        if let Some(cl) = self.sema.closures.get(&ty) {
            return unwrap_result_ok(&self.sema.types, cl.ret);
        }
        let ptid = self.sema.modules[self.mod_id]
            .traits
            .values()
            .copied()
            .find(|&tid| {
                let tr = &self.sema.traits[tid.0 as usize];
                tr.decl.name == "Parser" && tr.decl.generics.len() == 3
            })?;
        let (imp_idx, mut imp_sub, ..) =
            self.sema
                .find_trait_impl_method_ex(ty, "parse_next", Some(ptid), &[], true)?;
        let imp = self.sema.trait_impls[imp_idx].clone();
        let (_, targs) = imp.block.trait_path.as_ref()?;
        if targs.len() < 3 {
            return None;
        }
        if let GenericArg::Type(i_te) = &targs[0] {
            if let TypeExprKind::Path { segs, args } = &i_te.kind
                && segs.len() == 1
                && args.is_empty()
                && imp
                    .block
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
            {
                imp_sub.types.insert(segs[0].clone(), nom_i);
            } else {
                let mut ic = BTreeMap::new();
                self.sema.unify_type_expr(
                    i_te,
                    nom_i,
                    &imp.block.generics,
                    &mut imp_sub.types,
                    &mut ic,
                    imp.mod_id,
                    Some(ty),
                );
            }
        }
        let eff_nom_e = self.unwrap_winnow_parser_err(ptid, nom_e);
        if let GenericArg::Type(e_te) = &targs[2] {
            if let TypeExprKind::Path { segs, args } = &e_te.kind
                && segs.len() == 1
                && args.is_empty()
                && imp
                    .block
                    .generics
                    .iter()
                    .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
            {
                imp_sub.types.insert(segs[0].clone(), eff_nom_e);
            } else {
                let mut ic = BTreeMap::new();
                self.sema.unify_type_expr(
                    e_te,
                    eff_nom_e,
                    &imp.block.generics,
                    &mut imp_sub.types,
                    &mut ic,
                    imp.mod_id,
                    Some(ty),
                );
            }
        }
        let GenericArg::Type(o_te) = &targs[1] else {
            return None;
        };
        self.try_resolve_under(
            o_te,
            imp.mod_id,
            Some(ty),
            Some(&imp_sub),
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(super) fn infer_winnow_let_hints(
        &mut self,
        pat: &Pat,
        ie: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        nom_i: TypeId,
        nom_e: TypeId,
    ) -> Option<(
        Option<TypeId>,
        Option<(usize, TypeExpr, Option<SubstEnv>)>,
        Option<(Vec<TypeId>, Option<TypeId>)>,
    )> {
        fn expr_has_winnow_ambig(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && matches!(
                            segs.last().map(String::as_str),
                            Some("repeat" | "separated" | "repeat_till")
                        )
                    {
                        return true;
                    }
                    expr_has_winnow_ambig(callee) || args.iter().any(expr_has_winnow_ambig)
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    (method == "value"
                        && args.len() == 1
                        && (super::ast_util::is_bare_none_path(&args[0])
                            || super::ast_util::is_untyped_num_lit(&args[0])
                            || super::ast_util::is_untyped_int_expr(&args[0])))
                        || expr_has_winnow_ambig(receiver)
                        || args.iter().any(expr_has_winnow_ambig)
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().any(expr_has_winnow_ambig),
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. } => expr_has_winnow_ambig(inner),
                _ => false,
            }
        }
        fn peel_parse_next_and_pat<'a>(
            mut e: &'a Expr,
            mut p: &'a Pat,
        ) -> Option<(&'a Expr, &'a Pat)> {
            if let ExprKind::Try(inner) = &e.kind {
                e = inner;
            }
            let ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } = &e.kind
            else {
                return None;
            };
            if method != "parse_next" || args.len() != 1 {
                return None;
            }
            e = receiver;
            loop {
                if let ExprKind::MethodCall {
                    receiver: r,
                    method: m,
                    args: ma,
                    ..
                } = &e.kind
                    && matches!(m.as_str(), "with_span" | "with_taken")
                    && ma.is_empty()
                {
                    if let PatKind::Tuple { elems, .. } = &p.kind
                        && elems.len() == 2
                    {
                        p = &elems[0];
                        e = r;
                        continue;
                    }
                    return None;
                }
                break;
            }
            Some((e, p))
        }
        fn build_partial_from_pat(
            this: &mut BodyChecker<'_>,
            p: &Pat,
            scan_stmts: &[Stmt],
            tail: Option<&Expr>,
            block_expected: Option<TypeId>,
            sub: &mut SubstEnv,
            next_id: &mut usize,
        ) -> (TypeExpr, bool) {
            match &p.kind {
                PatKind::Ident {
                    name, subpat: None, ..
                } => {
                    if let Some(ty) =
                        this.scan_stmts_for_var_hint(name, scan_stmts, tail, block_expected)
                    {
                        let key = format!("__nom_hint_{}", *next_id);
                        *next_id += 1;
                        sub.types.insert(key.clone(), ty);
                        (
                            TypeExpr {
                                kind: TypeExprKind::Path {
                                    segs: vec![key],
                                    args: Vec::new(),
                                },
                                span: p.span,
                            },
                            true,
                        )
                    } else {
                        (
                            TypeExpr {
                                kind: TypeExprKind::Infer,
                                span: p.span,
                            },
                            false,
                        )
                    }
                }
                PatKind::Tuple { elems, .. } if !elems.is_empty() => {
                    let mut any = false;
                    let mut tes = Vec::with_capacity(elems.len());
                    for el in elems {
                        let (te, hit) = build_partial_from_pat(
                            this,
                            el,
                            scan_stmts,
                            tail,
                            block_expected,
                            sub,
                            next_id,
                        );
                        any |= hit;
                        tes.push(te);
                    }
                    (
                        TypeExpr {
                            kind: TypeExprKind::Tuple(tes),
                            span: p.span,
                        },
                        any,
                    )
                }
                _ => (
                    TypeExpr {
                        kind: TypeExprKind::Infer,
                        span: p.span,
                    },
                    false,
                ),
            }
        }
        fn find_alt_sibling<'a>(e: &'a Expr, var: &str) -> Option<&'a Expr> {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    if args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("alt")
                        && let ExprKind::Tuple(elems) = &args[0].kind
                        && elems.iter().any(|el| super::is_var_path(el, var))
                    {
                        return elems.iter().find(|el| !super::is_var_path(el, var));
                    }
                    find_alt_sibling(callee, var)
                        .or_else(|| args.iter().find_map(|a| find_alt_sibling(a, var)))
                }
                ExprKind::MethodCall { receiver, args, .. } => find_alt_sibling(receiver, var)
                    .or_else(|| args.iter().find_map(|a| find_alt_sibling(a, var))),
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. } => find_alt_sibling(inner, var),
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    es.iter().find_map(|x| find_alt_sibling(x, var))
                }
                ExprKind::IfLet {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } => find_alt_sibling(scrutinee, var)
                    .or_else(|| {
                        find_alt_sibling_stmts(&then_blk.stmts, then_blk.tail.as_deref(), var)
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|ee| find_alt_sibling(ee, var))
                    }),
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => find_alt_sibling(cond, var)
                    .or_else(|| {
                        find_alt_sibling_stmts(&then_blk.stmts, then_blk.tail.as_deref(), var)
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|ee| find_alt_sibling(ee, var))
                    }),
                ExprKind::Match { scrutinee, arms } => find_alt_sibling(scrutinee, var)
                    .or_else(|| arms.iter().find_map(|a| find_alt_sibling(&a.body, var))),
                ExprKind::Block { block, .. } => {
                    find_alt_sibling_stmts(&block.stmts, block.tail.as_deref(), var)
                }
                _ => None,
            }
        }
        fn find_alt_sibling_stmts<'a>(
            stmts: &'a [Stmt],
            tail: Option<&'a Expr>,
            var: &str,
        ) -> Option<&'a Expr> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let { init, else_blk, .. } => {
                        if let Some(found) = init.as_ref().and_then(|e| find_alt_sibling(e, var)) {
                            return Some(found);
                        }
                        if let Some(found) = else_blk
                            .as_ref()
                            .and_then(|b| find_alt_sibling_stmts(&b.stmts, b.tail.as_deref(), var))
                        {
                            return Some(found);
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(found) = find_alt_sibling(expr, var) {
                            return Some(found);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| find_alt_sibling(t, var))
        }

        // Case 1: `let <pat> = <parser>[.with_taken()|.with_span()]*.parse_next(i)[?];`
        if expr_has_winnow_ambig(ie)
            && let Some((_, peeled_pat)) = peel_parse_next_and_pat(ie, pat)
        {
            let mut sub = SubstEnv::default();
            let mut next_id = 0usize;
            let (pte, any) = build_partial_from_pat(
                self,
                peeled_pat,
                rem_stmts,
                tail,
                block_expected,
                &mut sub,
                &mut next_id,
            );
            if any {
                if let TypeExprKind::Path { segs, args } = &pte.kind
                    && segs.len() == 1
                    && args.is_empty()
                    && let Some(&ty) = sub.types.get(&segs[0])
                {
                    return Some((Some(ty), None, None));
                }
                return Some((None, Some((self.mod_id, pte, Some(sub))), None));
            }
        }

        // Case 2: `let p = <parser>; ... let <destr_pat> = p[.with_span()|.with_taken()]*.parse_next(i)[?];`
        if let PatKind::Ident {
            name: var_name,
            subpat: None,
            ..
        } = &pat.kind
        {
            if expr_has_winnow_ambig(ie) {
                for (di, dst) in rem_stmts.iter().enumerate() {
                    if let StmtKind::Let {
                        pat: dpat,
                        init: Some(die),
                        ..
                    } = &dst.kind
                        && let Some((base_e, peeled_dpat)) = peel_parse_next_and_pat(die, dpat)
                        && super::is_var_path(base_e, var_name)
                    {
                        let mut sub = SubstEnv::default();
                        let mut next_id = 0usize;
                        let (pte, any) = build_partial_from_pat(
                            self,
                            peeled_dpat,
                            &rem_stmts[di + 1..],
                            tail,
                            block_expected,
                            &mut sub,
                            &mut next_id,
                        );
                        if any {
                            if let TypeExprKind::Path { segs, args } = &pte.kind
                                && segs.len() == 1
                                && args.is_empty()
                                && let Some(&ty) = sub.types.get(&segs[0])
                            {
                                return Some((Some(ty), None, None));
                            }
                            return Some((None, Some((self.mod_id, pte, Some(sub))), None));
                        }
                    }
                }
            }

            // Case 3: `let v = ...value(None) / |i: &mut _| { ... Ok(None) }; ... alt((..., v, ...))`
            let needs_alt_hint = expr_has_winnow_ambig(ie)
                || matches!(&ie.kind, ExprKind::Closure { params, .. } if params.len() == 1);
            if needs_alt_hint
                && let Some(sib_raw) = find_alt_sibling_stmts(rem_stmts, tail, var_name)
            {
                let sib_expr = if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &sib_raw.kind
                    && segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    rem_stmts
                        .iter()
                        .find_map(|st| match &st.kind {
                            StmtKind::Let {
                                pat: lp,
                                init: Some(lie),
                                ..
                            } if matches!(
                                &lp.kind,
                                PatKind::Ident { name, subpat: None, .. } if name == &segs[0]
                            ) =>
                            {
                                Some(lie)
                            }
                            _ => None,
                        })
                        .unwrap_or(sib_raw)
                } else {
                    sib_raw
                };
                let prev_tok = self.try_ok_hint.take();
                let prev_ep = self.expected_partial_ty.take();
                let prev_cs = self.expected_closure_sig.take();
                let sib_ty_opt = self.check_expr(sib_expr, None).ok().map(|h| h.ty);
                self.try_ok_hint = prev_tok;
                self.expected_partial_ty = prev_ep;
                self.expected_closure_sig = prev_cs;
                if let Some(sib_ty) = sib_ty_opt
                    && let Some(out_ty) = self.resolve_winnow_parser_output(sib_ty, nom_i, nom_e, 0)
                {
                    let csig = if matches!(
                        &ie.kind,
                        ExprKind::Closure { params, .. } if params.len() == 1
                    ) && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(out_ty), MonoArg::Type(nom_e)],
                            ie.span,
                        ) {
                        let mut_i = self.sema.types.intern_ref(true, nom_i);
                        Some((vec![mut_i], Some(res_ty)))
                    } else {
                        None
                    };
                    return Some((Some(out_ty), None, csig));
                }
            }
        }
        None
    }
}
