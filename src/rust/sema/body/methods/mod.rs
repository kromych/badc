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

mod call_prep;
mod call_recv;
mod dispatch_inherent;
mod dispatch_trait;
mod iter_hint;
mod recv_expected_combinators;
mod recv_expected_conv;
mod recv_expected_try_iter;
mod recv_expected_unwrap;
mod trait_lookup;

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
    pub(in crate::rust::sema) fn traits_in_scope_for_method(
        &mut self,
        method: &str,
    ) -> Vec<crate::rust::sema::TraitId> {
        self.sema.sync_trait_item_indices();
        let Some(cand_tids) = self.sema.traits_by_method.get(method).cloned() else {
            return Vec::new();
        };
        if cand_tids.is_empty() {
            return Vec::new();
        }
        let mod_set = self.sema.mod_in_scope_traits(self.mod_id);
        let mut extra_set: Option<hashbrown::HashSet<crate::rust::sema::TraitId>> = None;
        let has_extra = self.impl_trait_id.is_some()
            || !self.param_trait_bound_hints.is_empty()
            || !self.ty_trait_bound_hints.is_empty();
        let mut out = Vec::new();
        if has_extra {
            let mut seeds: Vec<crate::rust::sema::TraitId> = Vec::new();
            if let Some(itid) = self.impl_trait_id {
                seeds.push(itid);
            }
            for hints in self
                .param_trait_bound_hints
                .values()
                .chain(self.ty_trait_bound_hints.values())
            {
                for &(btid, _) in hints {
                    seeds.push(btid);
                }
            }
            let extra = extra_set.get_or_insert_with(|| {
                let mut s = hashbrown::HashSet::new();
                for seed in seeds {
                    for stid in self.sema.collect_supertraits(seed) {
                        if s.insert(stid) {
                            let tr_mod = self.sema.traits[stid.0 as usize].mod_id;
                            let assoc_bounds: Vec<Vec<String>> = self.sema.traits[stid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .filter_map(|it| match it {
                                    TraitItem::Type {
                                        trait_bound_args, ..
                                    } => Some(
                                        trait_bound_args
                                            .iter()
                                            .map(|(bp, _)| bp.clone())
                                            .collect::<Vec<_>>(),
                                    ),
                                    _ => None,
                                })
                                .flatten()
                                .collect();
                            for bp in assoc_bounds {
                                if let Some(ab_tid) = self.sema.resolve_trait_path(&bp, tr_mod) {
                                    for ab_sup in self.sema.collect_supertraits(ab_tid) {
                                        s.insert(ab_sup);
                                    }
                                }
                            }
                        }
                    }
                }
                s
            });
            for tid in cand_tids {
                if mod_set.contains(&tid) || extra.contains(&tid) {
                    out.push(tid);
                }
            }
        } else {
            for tid in cand_tids {
                if mod_set.contains(&tid) {
                    out.push(tid);
                }
            }
        }
        out
    }

    pub(super) fn find_in_scope_trait_method_ex(
        &mut self,
        target_ty: TypeId,
        method: &str,
        in_scope: &[TraitId],
        trait_arg_tys: &[TypeId],
        require_self: bool,
        want_ref_opt: Option<bool>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        for &tid in in_scope {
            if let Some(m) = self.sema.find_trait_impl_method_ex(
                target_ty,
                method,
                Some(tid),
                trait_arg_tys,
                require_self,
            ) {
                if let Some(wr) = want_ref_opt
                    && matches!(
                        m.2.params.first(),
                        Some(FnParam::SelfParam { is_ref, .. }) if *is_ref != wr
                    )
                {
                    continue;
                }
                return Some(m);
            }
        }
        None
    }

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
        if let ExprKind::Call { callee, args } = &expr.kind
            && args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("Some")
        {
            return true;
        }
        if let ExprKind::Try(inner) = &expr.kind
            && let ExprKind::MethodCall(__mc) = &inner.kind
            && let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref()
            && method == "transpose"
            && args.is_empty()
        {
            return self.receiver_is_option_like(receiver);
        }
        if let ExprKind::Block { block, .. } = &expr.kind
            && block.stmts.is_empty()
            && let Some(t) = block.tail.as_deref()
        {
            return self.receiver_is_option_like(t);
        }
        if let ExprKind::Try(inner) = &expr.kind {
            let mut peeled = inner.as_ref();
            while let ExprKind::MethodCall(__mc) = &peeled.kind
                && let MethodCallExpr {
                    receiver, method, ..
                } = __mc.as_ref()
                && method == "map_err"
            {
                peeled = receiver;
            }
            if let ExprKind::MethodCall(__mc) = &peeled.kind
                && let MethodCallExpr {
                    receiver: tr_recv,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                && args.is_empty()
                && method == "transpose"
                && self.receiver_is_option_like(tr_recv)
            {
                return true;
            }
            if let ExprKind::MethodCall(__mc) = &peeled.kind
                && let MethodCallExpr {
                    receiver: m_recv,
                    method: m_name,
                    ..
                } = __mc.as_ref()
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
        if let ExprKind::MethodCall(__mc) = &expr.kind
            && let MethodCallExpr {
                receiver, method, ..
            } = __mc.as_ref()
        {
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
            if matches!(
                method.as_str(),
                "map"
                    | "and_then"
                    | "filter"
                    | "or"
                    | "or_else"
                    | "as_ref"
                    | "as_mut"
                    | "copied"
                    | "cloned"
            ) && self.receiver_is_option_like(receiver)
            {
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
        let Some((slot_idx, (slot_trait, _, decl_opt))) =
            slots.into_iter().enumerate().find(|(_, (st, mname, _))| {
                mname == method && required_trait.is_none_or(|rt| *st == Some(rt))
            })
        else {
            return Ok(None);
        };
        let Some((fdecl, trait_mod)) = decl_opt else {
            return Ok(None);
        };
        let subst = self.sema.dyn_trait_subst_for_slot(&dt, slot_trait);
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
        if required_trait.is_none()
            && args.iter().zip(param_tys.iter()).any(|(a, &pt)| {
                self.sema.types.is_numeric(pt)
                    && self.quick_infer_expr_ty(a).is_some_and(|at| {
                        at != pt
                            && at != TY_NEVER
                            && !self.sema.types.is_numeric(at)
                            && !matches!(
                                self.sema.types.get(at),
                                TypeKind::Ref { .. } | TypeKind::Ptr { .. } | TypeKind::DynTrait(_)
                            )
                    })
            })
            && self
                .sema
                .local_scope_traits(self.mod_id)
                .into_iter()
                .any(|tid| {
                    tid.0 as usize != dt.trait_id
                        && self
                            .sema
                            .find_trait_impl_method_ex(raw_recv.ty, method, Some(tid), &[], true)
                            .is_some()
                })
        {
            return Ok(None);
        }
        let saved_rfo = self.arg_future_output.take();
        let saved_tok = self.try_ok_hint.take();
        let saved_terr = self.try_err_hint.take();
        let saved_csig = self.expected_closure_sig.take();
        let hargs_res: Result<Vec<HirExpr>, RustError> = (|| {
            let mut hargs = Vec::with_capacity(args.len());
            for (a, &pt) in args.iter().zip(param_tys.iter()) {
                let ha = self.check_expr(a, Some(pt))?;
                hargs.push(self.coerce_expr(ha, pt)?);
            }
            Ok(hargs)
        })();
        self.arg_future_output = saved_rfo;
        self.try_ok_hint = saved_tok;
        self.try_err_hint = saved_terr;
        self.expected_closure_sig = saved_csig;
        let hargs = hargs_res?;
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
            kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                receiver: Box::new(final_recv),
                slot: slot_idx,
                args: hargs,
                self_param_ty,
                param_tys,
                ret_ty,
            })),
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
                block: Box::new(HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: tmp,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span,
                        }),
                        init: Some(Box::new(expr)),
                        span,
                    }],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty,
                        span,
                    })),
                    ty,
                    span,
                }),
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
}
