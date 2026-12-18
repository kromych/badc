//! Forward variable-use scanning and quick bottom-up expression type inference.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::token::FloatSuffix;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    expr_mentions_ident, expr_needs_inference_hint, is_untyped_float_expr, is_untyped_int_expr,
    is_var_path, pat_binds_any_mentioned, pat_binds_any_var, pat_binds_name, stmt_mentions_ident,
    stmts_mention_both, type_expr_has_infer, type_expr_mentions_ident,
    type_expr_mentions_ident_directly,
};

impl<'a> BodyChecker<'a> {
    fn has_cross_inst_from_impl(&mut self, eff_g: GenericTypeId, target_ty: TypeId) -> bool {
        let Some(from_tid) = self.sema.core_trait_id("convert", "From") else {
            return false;
        };
        self.sema.sync_trait_impl_index();
        let Some(idxs) = self.sema.trait_impls_by_trait.get(&from_tid).cloned() else {
            return false;
        };
        for idx in idxs {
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
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_g)
            {
                continue;
            }
            let Some(GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs: ssegs, .. },
                ..
            })) = imp_targs.first()
            else {
                continue;
            };
            if !self
                .sema
                .resolve_generic_type_path(ssegs, imp_mod)
                .is_some_and(|g| self.unwrap_generic_type_alias(g) == eff_g)
            {
                continue;
            }
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            self.sema.unify_type_expr(
                &imp_target,
                target_ty,
                &imp_gens,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                == Some(target_ty)
            {
                return true;
            }
        }
        false
    }

    pub(super) fn unwrap_var_use(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if segs.len() == 1
                && segs[0] == name
                && parent_ty_args.is_empty()
                && ty_args.is_empty() =>
            {
                Some(expected)
            }
            ExprKind::Block { block, .. }
                if block.stmts.is_empty()
                    && let Some(t) = block.tail.as_deref() =>
            {
                self.unwrap_var_use(t, name, expected)
            }
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.unwrap_var_use(inner, name, expected),
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if !self.sema.type_is_non_copy_for_capture(expected)
                || self.sema.types.is_unsized(expected) =>
            {
                let ref_ty = self.sema.types.intern_ref(false, expected);
                self.unwrap_var_use(inner, name, ref_ty)
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if !self.sema.types.is_unsized(expected)
                && is_var_path(inner, name)
                && let Some(tgid) = self.hint_target_gid
                && self.sema.generic_types[tgid.0 as usize].name == "ManuallyDrop"
                && let Ok(md_ty) = self.sema.instantiate_generic_type_mono(
                    tgid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                Some(md_ty)
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } if !self.sema.types.is_unsized(expected)
                && let Some(bgid) = self.sema.core_box_gid()
                && let Ok(box_ty) = self.sema.instantiate_generic_type_mono(
                    bgid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(inner, name, box_ty)
            }
            ExprKind::Unary {
                op:
                    UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut,
                expr: inner,
            } => {
                let pointee = self.sema.types.deref_inner(expected)?;
                if let TypeKind::DynTrait(dt) = self.sema.types.get(pointee).clone() {
                    if is_var_path(inner, name)
                        && self.hint_target_gid == self.sema.core_vec_gid()
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(cand_u8) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(TY_U8)],
                            expr.span,
                        )
                        && let Ok(cand_i32) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(TY_I32)],
                            expr.span,
                        )
                        && self.sema.type_implements_trait(
                            cand_u8,
                            crate::rust::sema::TraitId(dt.trait_id as u32),
                        )
                        && !self.sema.type_implements_trait(
                            cand_i32,
                            crate::rust::sema::TraitId(dt.trait_id as u32),
                        )
                    {
                        return Some(cand_u8);
                    }
                    return None;
                }
                if is_var_path(inner, name)
                    && let Some(tgid) = self.hint_target_gid
                    && self.sema.mono_type_origin.get(&pointee).map(|(g, _)| *g) != Some(tgid)
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    self.sema.sync_trait_impl_index();
                    let mut cand_idxs = Vec::new();
                    for head in [
                        crate::rust::sema::ImplTargetHead::Generic(tgid),
                        crate::rust::sema::ImplTargetHead::Unresolved,
                    ] {
                        if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(deref_tid, head))
                        {
                            cand_idxs.extend_from_slice(v);
                        }
                    }
                    for idx in cand_idxs {
                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                        let imp_block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                        let TypeExprKind::Path { segs: tsegs, .. } = &imp_block.target.kind else {
                            continue;
                        };
                        let Some(imp_gid) = self.sema.resolve_generic_type_path(tsegs, imp_mod)
                        else {
                            continue;
                        };
                        if self.unwrap_generic_type_alias(imp_gid) != tgid {
                            continue;
                        }
                        let Some(target_te) =
                            imp_block.items.iter().find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name, ty, .. } if name == "Target" => {
                                    Some(ty)
                                }
                                _ => None,
                            })
                        else {
                            continue;
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            target_te,
                            pointee,
                            &imp_block.generics,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            None,
                        );
                        if (!inf_t.is_empty() || !inf_c.is_empty())
                            && let Some(owner_ty) = self.try_resolve_under(
                                &imp_block.target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            return Some(owner_ty);
                        }
                    }
                }
                self.unwrap_var_use(inner, name, pointee)
            }
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOpKind::Add
                | BinOpKind::Sub
                | BinOpKind::Mul
                | BinOpKind::Div
                | BinOpKind::Rem
                | BinOpKind::BitAnd
                | BinOpKind::BitOr
                | BinOpKind::BitXor
                    if self.sema.types.is_numeric(expected) =>
                {
                    self.unwrap_var_use(lhs, name, expected)
                        .or_else(|| self.unwrap_var_use(rhs, name, expected))
                }
                BinOpKind::Shl | BinOpKind::Shr if self.sema.types.is_numeric(expected) => {
                    self.unwrap_var_use(lhs, name, expected)
                }
                _ => None,
            },
            ExprKind::ArrayRepeat { value, .. } => {
                let elem = match self.sema.types.get(expected) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => None,
                }?;
                self.unwrap_var_use(value, name, elem)
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name)
                    && !matches!(index.kind, ExprKind::Range { .. })
                    && self.hint_target_gid.is_none()
                    && !self.sema.types.is_unsized(expected) =>
            {
                let sl = self.sema.types.intern_slice(expected);
                Some(self.sema.types.intern_ref(false, sl))
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name)
                    && matches!(index.kind, ExprKind::Range { .. })
                    && matches!(self.sema.types.get(expected), TypeKind::Slice(_)) =>
            {
                Some(expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if (method == "clone" && args.is_empty())
                || (matches!(method.as_str(), "map_addr" | "with_addr") && args.len() == 1) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "then"
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.is_empty()
                    && let Some((ogid, omargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(ogid) == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(inner_t)) = omargs.first() =>
            {
                self.unwrap_var_use(body, name, inner_t)
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "spawn"
                    && args.len() == 2
                    && is_var_path(&args[1], name)
                    && let Some((tgid, tmargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[tgid.0 as usize].name == "Task"
                    && let Some(&MonoArg::Type(out_ty)) = tmargs.first()
                    && let Some(fut_tid) = self.sema.core_future_trait_id() =>
            {
                Some(self.sema.types.intern_dyn_trait(DynTraitType {
                    trait_id: fut_tid.0 as usize,
                    name: String::from("Future"),
                    type_args: Vec::new(),
                    assoc_bindings: vec![(String::from("Output"), out_ty)],
                    fn_sig: None,
                }))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "instrument"
                && args.len() == 1
                && let Some((igid, imargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[igid.0 as usize].name == "Instrumented"
                && let Some(&MonoArg::Type(inner_t)) = imargs.first() =>
            {
                self.unwrap_var_use(receiver, name, inner_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "unbound"
                && args.is_empty()
                && let Some((ugid, umargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[ugid.0 as usize].name == "UnboundedSender"
                && let Some(&sgid) = self.sema.modules
                    [self.sema.generic_types[ugid.0 as usize].mod_id]
                    .generic_types
                    .get("Sender")
                && let Ok(sender_ty) = self
                    .sema
                    .instantiate_generic_type_mono(sgid, umargs, expr.span) =>
            {
                self.unwrap_var_use(receiver, name, sender_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if ((method == "unwrap" && args.is_empty())
                || (method == "expect" && args.len() == 1))
                && is_var_path(receiver, name)
                && !self.sema.types.is_unsized(expected)
                && let Some(ogid) = self.sema.core_option_gid()
                && self.hint_target_gid == Some(ogid)
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                Some(opt_ty)
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "alloc"
                    && args.len() == 1
                    && let Some(inner_t) = self.sema.types.deref_inner(expected)
                    && !self.sema.types.is_unsized(inner_t) =>
            {
                self.unwrap_var_use(&args[0], name, inner_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "to_vec"
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(elem) = self.sema.vec_elem_ty(expected)
                && !self.sema.types.is_unsized(elem) =>
            {
                Some(self.sema.types.intern_slice(elem))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_ref" | "as_mut")
                && args.is_empty()
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = omargs.first()
                && let Some(inner_t) = self.sema.types.deref_inner(ref_ty)
                && !self.sema.types.is_unsized(inner_t)
                && let Ok(opt_t) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(inner_t)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_t)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "assume_alignment" | "bikeshed_recall_aligned"
            ) && args.is_empty() =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "as_ref"
                && args.is_empty()
                && is_var_path(receiver, name)
                && self.sema.mono_type_origin.contains_key(&expected) =>
            {
                // Reverse-infer inherent `as_ref(&self) -> GenericRet<T, N>` (e.g. `ring`'s
                // `AsChunksMut<T, N>::as_ref(&self) -> AsChunks<T, N>`).
                self.sema.sync_generic_impl_index();
                let cands = self
                    .sema
                    .generic_impl_method_index
                    .get("as_ref")
                    .cloned()
                    .unwrap_or_default();
                let mut uniq: Option<TypeId> = None;
                let mut multi = false;
                for (gi, ii) in cands {
                    let (imp_mod, imp_gens, imp_target, fdecl_opt) = {
                        let imp = &self.sema.generic_impls[gi];
                        let fd = match &imp.block.items[ii].kind {
                            ItemKind::Fn(f) if f.params.len() == 1 && !f.is_unsafe => {
                                Some(f.clone())
                            }
                            _ => None,
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            fd,
                        )
                    };
                    let Some(fdecl) = fdecl_opt else {
                        continue;
                    };
                    let Some(ref ret_te) = fdecl.ret else {
                        continue;
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        ret_te, expected, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(recv_ty) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        if uniq.is_some_and(|prev| prev != recv_ty) {
                            multi = true;
                            break;
                        }
                        uniq = Some(recv_ty);
                    }
                }
                if !multi { uniq } else { None }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some(found_recv) = {
                    let eff_gid = self.unwrap_generic_type_alias(tgid);
                    self.sema.sync_generic_impl_index();
                    let cands = self
                        .sema
                        .generic_impl_by_gid_method
                        .get(&(eff_gid, method.clone()))
                        .cloned()
                        .unwrap_or_default();
                    let mut found_recv = None;
                    for (gi_idx, item_idx) in cands {
                        let (imp_mod, imp_gens, imp_target, fdecl) = {
                            let imp = &self.sema.generic_impls[gi_idx];
                            let ItemKind::Fn(f) = &imp.block.items[item_idx].kind else {
                                continue;
                            };
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                f.clone(),
                            )
                        };
                        if fdecl.params.len() != args.len() + 1
                            || !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        {
                            continue;
                        }
                        let Some(ref ret_te) = fdecl.ret else {
                            continue;
                        };
                        let eff_ret_te =
                            super::ast_util::replace_self_type_expr(ret_te, &imp_target);
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &eff_ret_te,
                            expected,
                            &imp_gens,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            None,
                        );
                        let has_invalid_unsized = inf_t.iter().any(|(pname, &pty)| {
                            self.sema.types.is_unsized(pty)
                                && !imp_gens.iter().any(|gp| {
                                    matches!(
                                        gp,
                                        GenericParam::Type { name, trait_bounds, .. }
                                            if name == pname
                                                && trait_bounds
                                                    .iter()
                                                    .any(|b| b.last().map(String::as_str) == Some("?Sized"))
                                    )
                                })
                        });
                        if !has_invalid_unsized
                            && (!inf_t.is_empty() || !inf_c.is_empty())
                            && let Some(rty) = self.try_resolve_under(
                                &imp_target,
                                imp_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            )
                        {
                            found_recv = Some(rty);
                            break;
                        }
                    }
                    found_recv
                } =>
            {
                Some(found_recv)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "collect"
                && args.is_empty()
                && let Some(elem_ty) = self.sema.vec_elem_ty(expected)
                && let ExprKind::MethodCall {
                    method: mm,
                    args: margs,
                    ..
                } = &receiver.kind
                && mm == "map"
                && margs.len() == 1
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &margs[0].kind
                && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                && expr_mentions_ident(cbody, name) =>
            {
                let tail_e = match &cbody.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref(),
                    _ => Some(cbody.as_ref()),
                };
                tail_e.and_then(|te| self.unwrap_var_use(te, name, elem_ty))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_slice" | "as_mut_slice")
                && args.is_empty()
                && let Some(inner) = self.sema.types.deref_inner(expected)
                && let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                && !self.sema.types.is_unsized(elem)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, vty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(mgid) = self.hint_target_gid
                && matches!(
                    self.sema.generic_types[mgid.0 as usize].name.as_str(),
                    "MaybeUninit" | "Vec"
                )
                && let Some(pointee) = match self.sema.types.get(expected) {
                    TypeKind::Ptr { inner, .. } => Some(*inner),
                    _ => None,
                }
                && !self.sema.types.is_unsized(pointee)
                && let Ok(mu_ty) = self.sema.instantiate_generic_type_mono(
                    mgid,
                    vec![MonoArg::Type(pointee)],
                    expr.span,
                ) =>
            {
                Some(mu_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_slice" | "as_mut_slice")
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(vgid) = self.sema.core_vec_gid()
                && self.hint_target_gid.is_none_or(|g| g == vgid)
                && let Some(inner) = self.sema.types.deref_inner(expected)
                && let TypeKind::Slice(elem) | TypeKind::Array { elem, .. } =
                    self.sema.types.get(inner).clone()
                && !self.sema.types.is_unsized(elem)
                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                Some(vt)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into"
                && args.is_empty()
                && is_var_path(receiver, name)
                && self
                    .hint_target_gid
                    .is_some_and(|g| Some(g) == self.sema.core_vec_gid())
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Some(inner) = self
                    .sema
                    .box_inner_ty(expected)
                    .or_else(|| self.sema.rc_inner_ty(expected))
                && let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                Some(vt)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "as_ptr"
                && args.is_empty()
                && is_var_path(receiver, name)
                && self
                    .hint_target_gid
                    .is_some_and(|g| self.sema.generic_types[g.0 as usize].name == "NonNull")
                && let TypeKind::Ptr {
                    mutable: true,
                    inner: pointee,
                } = *self.sema.types.get(expected)
                && let Some(nn_gid) = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ptr"),
                        String::from("NonNull"),
                    ],
                    self.mod_id,
                )
                && let Ok(nn_ty) = self.sema.instantiate_generic_type_mono(
                    nn_gid,
                    vec![MonoArg::Type(pointee)],
                    expr.span,
                ) =>
            {
                Some(nn_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_mut_ptr" | "as_ptr")
                && args.is_empty()
                && is_var_path(receiver, name)
                && self.hint_target_gid.is_none()
                && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(expected)
                && !self.sema.types.is_unsized(inner) =>
            {
                Some(self.sema.types.intern_slice(inner))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && !is_var_path(receiver, name)
                && expr_mentions_ident(receiver, name)
                && let ExprKind::Call { callee, .. } = &receiver.kind
                && let ExprKind::Path { segs, .. } = &callee.kind
                && segs.len() >= 2
                && let Some(raw_cgid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some(from_src_ty) =
                    {
                        let eff_gid = self.unwrap_generic_type_alias(raw_cgid);
                        let mut uniq: Option<TypeId> = None;
                        let mut multi = false;
                        if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                            self.sema.sync_trait_impl_index();
                            let cands = self.sema.collect_trait_impl_candidates(from_tid, expected);
                            for idx in cands {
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
                                let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                                    continue;
                                };
                                let Some(subst) = self.sema.match_impl_target(
                                    &imp_gens,
                                    &imp_target,
                                    expected,
                                    imp_mod,
                                ) else {
                                    continue;
                                };
                                self.sema.push_subst(subst);
                                let src_ty =
                                    self.sema.resolve_type(src_te, imp_mod, Some(expected)).ok();
                                self.sema.pop_subst();
                                if let Some(sty) = src_ty
                                    && self.sema.mono_type_origin.get(&sty).is_some_and(
                                        |&(og, _)| self.unwrap_generic_type_alias(og) == eff_gid,
                                    )
                                {
                                    if uniq.is_some_and(|u| u != sty) {
                                        multi = true;
                                        break;
                                    }
                                    uniq = Some(sty);
                                }
                            }
                        }
                        if !multi { uniq } else { None }
                    } =>
            {
                self.unwrap_var_use(receiver, name, from_src_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some(from_src_ty) =
                    {
                        let eff_gid = self.unwrap_generic_type_alias(tgid);
                        let mut uniq: Option<TypeId> = None;
                        let mut multi = false;
                        if let Some(from_tid) = self.sema.core_trait_id("convert", "From") {
                            self.sema.sync_trait_impl_index();
                            let cands = self.sema.collect_trait_impl_candidates(from_tid, expected);
                            for idx in cands {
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
                                let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                                    continue;
                                };
                                let Some(subst) = self.sema.match_impl_target(
                                    &imp_gens,
                                    &imp_target,
                                    expected,
                                    imp_mod,
                                ) else {
                                    continue;
                                };
                                self.sema.push_subst(subst);
                                let src_ty =
                                    self.sema.resolve_type(src_te, imp_mod, Some(expected)).ok();
                                self.sema.pop_subst();
                                if let Some(sty) = src_ty
                                    && self.sema.mono_type_origin.get(&sty).is_some_and(
                                        |&(og, _)| self.unwrap_generic_type_alias(og) == eff_gid,
                                    )
                                {
                                    if uniq.is_some_and(|u| u != sty) {
                                        multi = true;
                                        break;
                                    }
                                    uniq = Some(sty);
                                }
                            }
                        }
                        if !multi { uniq } else { None }
                    } =>
            {
                Some(from_src_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } if method == "into"
                && ty_args.is_empty()
                && args.is_empty()
                && is_var_path(receiver, name)
                && !self.hint_prefer_slice
                && !self.hint_prefer_int
                && !self.sema.types.is_unsized(expected)
                && !self.sema.types.is_int(expected)
                && self.hint_target_gid.is_none_or(|tgid| {
                    self.sema
                        .mono_type_origin
                        .get(&expected)
                        .is_some_and(|(og, _)| *og == tgid)
                })
                && !self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid()) =>
            {
                // Identity `From<T> for T`: when `x.into()` is passed where concrete `expected`
                // is required (e.g. `rustix` `syscall!(..., buf_addr_mut, buf_len)` where
                // `let (buf_addr_mut, buf_len) = slice_mut(buf);`), `x` can have type `expected`.
                // For non-generic concrete types with explicit `From<U>` impls (e.g. error enums
                // like `WorkerError` implementing `From<Cancelled>`), `x` may have source type
                // `U` instead of `expected`, so avoid guessing `expected`.
                let has_explicit_from =
                    self.sema
                        .core_trait_id("convert", "From")
                        .is_some_and(|from_tid| {
                            self.sema.sync_trait_impl_index();
                            let concrete_hit = self
                                .sema
                                .trait_impls_by_trait_head
                                .get(&(
                                    from_tid,
                                    crate::rust::sema::ImplTargetHead::Concrete(expected),
                                ))
                                .is_some_and(|v| !v.is_empty());
                            let generic_hit = self
                                .sema
                                .mono_type_origin
                                .get(&expected)
                                .and_then(|(gid, _)| {
                                    let eff = self.unwrap_generic_type_alias(*gid);
                                    self.sema.trait_impls_by_trait_head.get(&(
                                        from_tid,
                                        crate::rust::sema::ImplTargetHead::Generic(eff),
                                    ))
                                })
                                .is_some_and(|v| !v.is_empty());
                            let secondary_hit = self
                                .sema
                                .secondary_head_for_ty(expected)
                                .and_then(|sh| {
                                    self.sema.trait_impls_by_trait_head.get(&(from_tid, sh))
                                })
                                .is_some_and(|v| !v.is_empty());
                            if concrete_hit || generic_hit || secondary_hit {
                                return true;
                            }
                            self.sema
                                .trait_impls_by_trait_head
                                .get(&(from_tid, crate::rust::sema::ImplTargetHead::Unresolved))
                                .cloned()
                                .is_some_and(|v| {
                                    v.into_iter().any(|idx| {
                                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                                        let imp_gens =
                                            self.sema.trait_impls[idx].block.generics.clone();
                                        let imp_target =
                                            self.sema.trait_impls[idx].block.target.clone();
                                        self.sema
                                            .match_impl_target(
                                                &imp_gens,
                                                &imp_target,
                                                expected,
                                                imp_mod,
                                            )
                                            .is_some()
                                    })
                                })
                        });
                if has_explicit_from {
                    None
                } else {
                    Some(expected)
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "ok_or" | "ok_or_else")
                && args.len() == 1
                && let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                && let Some(ok_v) = et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                && let Some(ogid) = self.sema.core_option_gid()
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(ok_v.fields[0].ty)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_ty)
            }
            ExprKind::Try(inner) => {
                let ret_is_option = !self.is_inferring_ret
                    && matches!(
                        self.sema.types.get(self.ret_ty),
                        TypeKind::Enum(ret_et)
                            if ret_et.variants.iter().any(|v| v.name == "Some" && v.fields.len() == 1)
                                && ret_et.variants.iter().any(|v| v.name == "None" && v.fields.is_empty())
                                && !ret_et.variants.iter().any(|v| v.name == "Err")
                    );
                if ret_is_option
                    && let Some(ogid) = self.sema.core_option_gid()
                    && (!is_var_path(inner, name) || self.hint_target_gid.is_none_or(|g| g == ogid))
                {
                    if let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(expected)],
                        expr.span,
                    ) {
                        return self.unwrap_var_use(inner, name, opt_ty);
                    }
                    return None;
                }
                if let Some(rgid) = self.sema.core_result_gid()
                    && (!is_var_path(inner, name) || self.hint_target_gid.is_none_or(|g| g == rgid))
                {
                    let err_ty = self
                        .try_err_hint
                        .or_else(|| {
                            if !self.is_inferring_ret
                                && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty)
                            {
                                ret_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)
                            } else {
                                None
                            }
                        })
                        .unwrap_or(TY_UNIT);
                    if let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(expected), MonoArg::Type(err_ty)],
                        expr.span,
                    ) {
                        self.unwrap_var_use(inner, name, res_ty)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::Field { base, field }
                if !matches!(field, FieldName::Named(fnm) if fnm == "await")
                    && is_var_path(base, name)
                    && let Some(tgid) = self.hint_target_gid =>
            {
                let tpl = self.sema.generic_types[tgid.0 as usize].clone();
                let field_ty_expr = match (&tpl.kind, field) {
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Named(fname),
                    ) => {
                        if let StructKind::Named(nfs) = &sd.kind {
                            nfs.iter().find(|f| f.name == *fname).map(|f| f.ty.clone())
                        } else {
                            None
                        }
                    }
                    (
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd),
                        FieldName::Index(fidx),
                    ) => {
                        if let StructKind::Tuple(tfs) = &sd.kind {
                            tfs.get(*fidx as usize).map(|f| f.ty.clone())
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(fty_te) = field_ty_expr {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &fty_te,
                        expected,
                        &tpl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        tpl.mod_id,
                        None,
                    );
                    if let Ok((_, margs)) = self.finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &inf_t,
                        &inf_c,
                        tpl.mod_id,
                        expr.span,
                    ) {
                        self.sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                            .ok()
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args: m_ty_args,
                args,
            } if args.is_empty()
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid.or_else(|| {
                    self.sema
                        .mono_type_origin
                        .get(&expected)
                        .map(|&(g, _)| g)
                        .filter(|&g| self.sema.generic_types[g.0 as usize].name == "Ptr")
                })
                && !matches!(
                    method.as_str(),
                    "into" | "unwrap" | "expect" | "collect" | "into_iter" | "iter" | "iter_mut"
                ) =>
            {
                let is_ptr_gid = self.sema.generic_types[tgid.0 as usize].name == "Ptr";
                let mut matched_ty: Option<TypeId> = None;
                let mut ambiguous = false;
                self.sema.sync_generic_impl_index();
                let cand_gis = self
                    .sema
                    .generic_impls_by_gid
                    .get(&tgid)
                    .cloned()
                    .unwrap_or_default();
                for gi in cand_gis {
                    let (imp_mod, imp_gens, f_gens, imp_target, ret_te) = {
                        let imp = &self.sema.generic_impls[gi];
                        let Some(fdecl) = imp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(f)
                                if f.name == *method
                                    && (f.generics.is_empty()
                                        || (is_ptr_gid && !m_ty_args.is_empty()))
                                    && f.params.len() == 1
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    ) =>
                            {
                                Some(f)
                            }
                            _ => None,
                        }) else {
                            continue;
                        };
                        let Some(rt) = fdecl.ret.clone() else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            fdecl.generics.clone(),
                            imp.block.target.clone(),
                            rt,
                        )
                    };
                    let mut all_gens = imp_gens.clone();
                    all_gens.extend(f_gens.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_te, expected, &all_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if is_ptr_gid && !inf_t.is_empty() && imp_gens.len() >= 2 {
                        for gp in &imp_gens {
                            if let GenericParam::Type { name: gname, .. } = gp {
                                inf_t.entry(gname.clone()).or_insert(TY_UNIT);
                            }
                        }
                    }
                    let mut subst = SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    };
                    self.sema
                        .bind_generic_trait_bound_args(&imp_gens, imp_mod, None, &mut subst);
                    self.sema.push_subst(subst);
                    let target_res = self.sema.resolve_type(&imp_target, imp_mod, None).ok();
                    self.sema.pop_subst();
                    if let Some(tty) = target_res {
                        if matched_ty.is_some_and(|prev| prev != tty) {
                            ambiguous = true;
                            break;
                        }
                        matched_ty = Some(tty);
                    }
                }
                if !ambiguous { matched_ty } else { None }
            }
            ExprKind::Index { base, index }
                if is_var_path(base, name) && !matches!(index.kind, ExprKind::Range { .. }) =>
            {
                Some(self.sema.types.intern_slice(expected))
            }
            ExprKind::MethodCall {
                receiver, method, ..
            } if matches!(method.as_str(), "or_else" | "or")
                && expr_mentions_ident(receiver, name) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map_err" && args.len() == 1 && expr_mentions_ident(receiver, name) => {
                let err_in = match &args[0].kind {
                    ExprKind::Closure {
                        params,
                        body: cbody,
                        ..
                    } if params.len() == 1 => {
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
                                PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } => self.scan_expr_for_var_hint(pname, cbody),
                                _ => None,
                            })
                    }
                    ExprKind::Path { segs, .. } => self
                        .sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .and_then(|fid| {
                            let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                            (ps.len() == 1).then(|| ps[0])
                        }),
                    _ => None,
                };
                let et_in = err_in?;
                if let Some(res_gid) = self.sema.core_result_gid()
                    && let TypeKind::Enum(exp_et) = self.sema.types.get(expected).clone()
                    && let Some(ok_v) = exp_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    && let Ok(in_res) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(et_in)],
                        expr.span,
                    )
                {
                    self.unwrap_var_use(receiver, name, in_res)
                } else {
                    None
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "try_into"
                && args.is_empty()
                && expr_mentions_ident(receiver, name)
                && let Some((rgid, rargs)) = self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[rgid.0 as usize].name == "Result"
                && let Some(&MonoArg::Type(ok_ty)) = rargs.first()
                && let TypeKind::Array { elem, .. } = *self.sema.types.get(ok_ty)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vec_ty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, vec_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            ) && is_var_path(receiver, name)
                && let Some(rgid) = self.sema.core_result_gid()
                && self.hint_target_gid == Some(rgid)
                && let Some(err_ty) = self.try_err_hint
                && !self.sema.types.is_unsized(expected)
                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(expected), MonoArg::Type(err_ty)],
                    expr.span,
                ) =>
            {
                Some(res_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default"
            ) && !(method == "unwrap_or_else"
                && args.first().is_some_and(
                    |a| matches!(&a.kind, ExprKind::Closure { params, .. } if !params.is_empty()),
                ))
                && expr_mentions_ident(receiver, name)
                && let Some(ogid) = self.sema.core_option_gid()
                && (!is_var_path(receiver, name)
                    || self.hint_target_gid.is_none_or(|g| g == ogid))
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(expected)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "collect" && args.is_empty() => {
                let elem_ty = self
                    .sema
                    .vec_elem_ty(expected)
                    .or_else(|| {
                        let (gid, margs) = self.sema.mono_type_origin.get(&expected).cloned()?;
                        match self.sema.generic_types[gid.0 as usize].name.as_str() {
                            "HashMap" | "BTreeMap" | "IndexMap" => {
                                if let (Some(MonoArg::Type(k)), Some(MonoArg::Type(v))) =
                                    (margs.first(), margs.get(1))
                                {
                                    Some(self.sema.types.intern_tuple(vec![*k, *v]))
                                } else {
                                    None
                                }
                            }
                            "HashSet" | "BTreeSet" | "VecDeque" | "BinaryHeap" | "IndexSet"
                            | "UnordSet" => match margs.first() {
                                Some(MonoArg::Type(e)) => Some(*e),
                                _ => None,
                            },
                            _ => None,
                        }
                    })
                    .or_else(|| {
                        let inner = self
                            .sema
                            .box_inner_ty(expected)
                            .or_else(|| self.sema.types.deref_inner(expected))
                            .unwrap_or(expected);
                        match self.sema.types.get(inner) {
                            TypeKind::Slice(e) => Some(*e),
                            _ => None,
                        }
                    })?;
                self.unwrap_var_use(receiver, name, elem_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "chain" && args.len() == 1 => {
                let target_wrap = |this: &mut Self, elem: TypeId, sp: Span| -> Option<TypeId> {
                    if this.sema.types.is_unsized(elem) {
                        return None;
                    }
                    let tgid = this.hint_target_gid?;
                    let base_gid = this.unwrap_generic_type_alias(tgid);
                    if matches!(
                        this.sema.generic_types[base_gid.0 as usize].name.as_str(),
                        "Option"
                            | "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "IndexSet"
                            | "UnordSet"
                    ) {
                        this.sema
                            .instantiate_generic_type_mono(tgid, vec![MonoArg::Type(elem)], sp)
                            .ok()
                    } else {
                        None
                    }
                };
                if is_var_path(&args[0], name)
                    && let Some(ct) = target_wrap(self, expected, expr.span)
                {
                    return Some(ct);
                }
                if is_var_path(receiver, name)
                    && let Some(ct) = target_wrap(self, expected, expr.span)
                {
                    return Some(ct);
                }
                self.unwrap_var_use(&args[0], name, expected)
                    .or_else(|| self.unwrap_var_use(receiver, name, expected))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "fold" && args.len() == 2 => {
                if let Some(t) = self.unwrap_var_use(&args[0], name, expected) {
                    return Some(t);
                }
                // `ms.iter().filter(|(g, _)| ...).fold(0, |a, (_, v)| a | v)` with expected `i64`:
                // combine tuple-element slot hints from `fold` (with `a: expected`) and upstream `filter`!
                if let ExprKind::Closure {
                    params: fparams,
                    body: fbody,
                    ..
                } = &args[1].kind
                    && fparams.len() == 2
                {
                    let mut root = receiver.as_ref();
                    let mut filter_closures: Vec<(&[ClosureParam], &Expr)> = Vec::new();
                    let mut saw_iter = false;
                    loop {
                        match &root.kind {
                            ExprKind::MethodCall {
                                receiver: r2,
                                method: m2,
                                args: a2,
                                ..
                            } if m2 == "filter" && a2.len() == 1 => {
                                if let ExprKind::Closure {
                                    params: fp,
                                    body: fb,
                                    ..
                                } = &a2[0].kind
                                {
                                    filter_closures.push((fp.as_slice(), fb.as_ref()));
                                }
                                root = r2;
                            }
                            ExprKind::MethodCall {
                                receiver: r2,
                                method: m2,
                                args: a2,
                                ..
                            } if matches!(m2.as_str(), "iter" | "into_iter" | "iter_mut")
                                && a2.is_empty() =>
                            {
                                saw_iter = true;
                                root = r2;
                                break;
                            }
                            _ => break,
                        }
                    }
                    if saw_iter && is_var_path(root, name) {
                        fn peel_ref_pat(p: &Pat) -> &Pat {
                            match &p.kind {
                                PatKind::Ref { inner, .. } => inner.as_ref(),
                                _ => p,
                            }
                        }
                        let item_pat = peel_ref_pat(&fparams[1].pat);
                        if let PatKind::Tuple {
                            elems: telems,
                            rest_pos: None,
                        } = &item_pat.kind
                            && !telems.is_empty()
                        {
                            let mut slots: Vec<Option<TypeId>> = vec![None; telems.len()];
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&fparams[0].pat, expected, "");
                            for (j, tp) in telems.iter().enumerate() {
                                if let PatKind::Ident {
                                    name: pn,
                                    subpat: None,
                                    ..
                                } = &peel_ref_pat(tp).kind
                                    && let Some(raw) = self.scan_expr_for_var_hint(pn, fbody)
                                {
                                    slots[j] =
                                        Some(self.sema.types.deref_inner(raw).unwrap_or(raw));
                                }
                            }
                            self.hint_env.truncate(mark);
                            for (fcp, fcb) in filter_closures {
                                if fcp.len() == 1
                                    && let PatKind::Tuple {
                                        elems: felems,
                                        rest_pos: None,
                                    } = &peel_ref_pat(&fcp[0].pat).kind
                                    && felems.len() == slots.len()
                                {
                                    for (j, fp) in felems.iter().enumerate() {
                                        if slots[j].is_none()
                                            && let PatKind::Ident {
                                                name: pn,
                                                subpat: None,
                                                ..
                                            } = &peel_ref_pat(fp).kind
                                            && let Some(raw) = self.scan_expr_for_var_hint(pn, fcb)
                                        {
                                            slots[j] = Some(
                                                self.sema.types.deref_inner(raw).unwrap_or(raw),
                                            );
                                        }
                                    }
                                }
                            }
                            if slots.iter().all(Option::is_some) {
                                let tup = self
                                    .sema
                                    .types
                                    .intern_tuple(slots.into_iter().flatten().collect());
                                return Some(self.sema.types.intern_slice(tup));
                            }
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "map"
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                    && expr_mentions_ident(cbody, name)
                    && let Some((gid, margs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && (Some(gid) == self.sema.core_option_gid()
                        || Some(gid) == self.sema.core_result_gid())
                    && let Some(&MonoArg::Type(mapped_ty)) = margs.first() =>
            {
                self.unwrap_var_use(cbody, name, mapped_ty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(out_ty)) = omargs.first()
                && let TypeKind::Tuple(out_tup) = self.sema.types.get(out_ty).clone()
                && let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.len() == 1
                && let PatKind::Tuple {
                    elems: pat_elems, ..
                } = &params[0].pat.kind
                && let ExprKind::Tuple(body_elems) = &body.kind
                && pat_elems.len() == out_tup.elems.len()
                && body_elems.len() == out_tup.elems.len() =>
            {
                let mut in_elems = Vec::with_capacity(pat_elems.len());
                let mut all_ok = true;
                let mut any_by_ref = false;
                for ((pe, be), &et) in pat_elems
                    .iter()
                    .zip(body_elems.iter())
                    .zip(out_tup.elems.iter())
                {
                    if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &pe.kind
                        && let Some(pt) = self.unwrap_var_use(be, pname, et)
                    {
                        if let Some(derefed) = self.sema.types.deref_inner(pt)
                            && !self.sema.types.is_unsized(derefed)
                        {
                            any_by_ref = true;
                            in_elems.push(derefed);
                        } else {
                            in_elems.push(pt);
                        }
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    let in_tup = self.sema.types.intern_tuple(in_elems);
                    let wrapped = if any_by_ref {
                        self.sema.types.intern_ref(false, in_tup)
                    } else {
                        in_tup
                    };
                    if let Ok(opt_in) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(wrapped)],
                        expr.span,
                    ) {
                        self.unwrap_var_use(receiver, name, opt_in)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && expr_mentions_ident(receiver, name)
                && let ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } = &args[0].kind
                && cparams.len() == 1 =>
            {
                let monad_wrap: Option<(GenericTypeId, TypeId, Option<TypeId>)> =
                    if is_var_path(receiver, name)
                        && let Some((gid, margs)) =
                            self.sema.mono_type_origin.get(&expected).cloned()
                        && (Some(gid) == self.sema.core_option_gid()
                            || Some(gid) == self.sema.core_result_gid())
                        && let Some(&MonoArg::Type(out_ty)) = margs.first()
                        && self.hint_target_gid.is_none_or(|tg| tg == gid)
                    {
                        let body_is_monad = {
                            let mut t = cbody.as_ref();
                            while let ExprKind::Block { block, .. } = &t.kind {
                                if let Some(bt) = block.tail.as_deref() {
                                    t = bt;
                                } else {
                                    break;
                                }
                            }
                            matches!(
                                &t.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("None")
                            ) || matches!(
                                &t.kind,
                                ExprKind::Call { callee, args: ca }
                                    if ca.len() == 1
                                        && matches!(
                                            &callee.kind,
                                            ExprKind::Path { segs, .. }
                                                if matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("Some" | "Ok" | "Err")
                                                )
                                        )
                            )
                        };
                        if body_is_monad {
                            None
                        } else {
                            let err_ty = if Some(gid) == self.sema.core_result_gid() {
                                match margs.get(1) {
                                    Some(&MonoArg::Type(et)) => Some(et),
                                    _ => None,
                                }
                            } else {
                                None
                            };
                            Some((gid, out_ty, err_ty))
                        }
                    } else {
                        None
                    };
                let body_expected = monad_wrap.map_or(expected, |(_, out_ty, _)| out_ty);
                let in_item_opt = {
                    let saved_tgid = self.hint_target_gid.take();
                    let res = match &cparams[0].pat.kind {
                        PatKind::Ident {
                            name: pname,
                            subpat: None,
                            ..
                        } => self.unwrap_var_use(cbody, pname, body_expected),
                        PatKind::Tuple {
                            elems: pats,
                            rest_pos: None,
                        } if !pats.is_empty() => {
                            let mut slot_tys = Vec::with_capacity(pats.len());
                            let mut all_ok = true;
                            for p in pats {
                                if let PatKind::Ident {
                                    name: pname,
                                    subpat: None,
                                    ..
                                } = &p.kind
                                    && let Some(st) =
                                        self.unwrap_var_use(cbody, pname, body_expected)
                                {
                                    slot_tys.push(st);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            all_ok.then(|| self.sema.types.intern_tuple(slot_tys))
                        }
                        _ => None,
                    };
                    self.hint_target_gid = saved_tgid;
                    res
                };
                in_item_opt.and_then(|in_item| {
                    let recv_exp = if let Some((gid, _, err_ty)) = monad_wrap {
                        if self.sema.types.is_unsized(in_item) {
                            return None;
                        }
                        let margs = if let Some(et) = err_ty {
                            vec![MonoArg::Type(in_item), MonoArg::Type(et)]
                        } else {
                            vec![MonoArg::Type(in_item)]
                        };
                        self.sema
                            .instantiate_generic_type_mono(gid, margs, expr.span)
                            .ok()?
                    } else {
                        in_item
                    };
                    self.unwrap_var_use(receiver, name, recv_exp)
                })
            }
            ExprKind::Index { base, index } => {
                if matches!(index.kind, ExprKind::Range { .. }) {
                    if let TypeKind::Slice(elem) = self.sema.types.get(expected).clone() {
                        if let Some(t) = self.unwrap_var_use(base, name, expected) {
                            return Some(t);
                        }
                        if let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                        {
                            if let Some(t) = self.unwrap_var_use(base, name, vty) {
                                return Some(t);
                            }
                            let ref_vty = self.sema.types.intern_ref(false, vty);
                            if let Some(t) = self.unwrap_var_use(base, name, ref_vty) {
                                return Some(t);
                            }
                        }
                    }
                } else if !self.sema.types.is_unsized(expected) {
                    let sl = self.sema.types.intern_slice(expected);
                    if let Some(t) = self.unwrap_var_use(base, name, sl) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Field {
                base,
                field: FieldName::Named(fnm),
            } if fnm == "await"
                && is_var_path(base, name)
                && let Some(raw_tgid) = self.hint_target_gid
                && let Some(fut_tid) = self.sema.core_future_trait_id() =>
            {
                let tgid = self.unwrap_generic_type_alias(raw_tgid);
                let unwrapped_opt = self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .and_then(|(g, ma)| {
                        (Some(*g) == self.sema.core_option_gid()).then(|| match ma.first() {
                            Some(MonoArg::Type(t)) => Some(*t),
                            _ => None,
                        })
                    })
                    .flatten();
                self.sema.sync_trait_impl_index();
                let mut cand_idxs = Vec::new();
                for head in [
                    crate::rust::sema::ImplTargetHead::Generic(tgid),
                    crate::rust::sema::ImplTargetHead::Unresolved,
                ] {
                    if let Some(v) = self.sema.trait_impls_by_trait_head.get(&(fut_tid, head)) {
                        cand_idxs.extend_from_slice(v);
                    }
                }
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    let TypeExprKind::Path { segs: tsegs, .. } = &imp_target.kind else {
                        continue;
                    };
                    if self
                        .sema
                        .resolve_generic_type_path(tsegs, imp_mod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        != Some(tgid)
                    {
                        continue;
                    }
                    let Some(out_te) =
                        self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::TypeAlias { name: an, ty, .. } if an == "Output" => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                    else {
                        continue;
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &out_te, expected, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                    );
                    if inf_t.is_empty()
                        && inf_c.is_empty()
                        && let Some(inner_ok) = unwrapped_opt
                    {
                        let (umod, exp_out) =
                            self.expand_type_alias_for_unify(imp_mod, out_te.clone());
                        if let TypeExprKind::Path {
                            segs: osegs,
                            args: oargs,
                        } = &exp_out.kind
                            && matches!(osegs.last().map(String::as_str), Some("Result" | "Option"))
                            && let Some(GenericArg::Type(ok_te)) = oargs.first()
                        {
                            self.sema.unify_type_expr(
                                ok_te, inner_ok, &imp_gens, &mut inf_t, &mut inf_c, umod, None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(recv_ty) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        return Some(recv_ty);
                    }
                }
                None
            }
            ExprKind::Range { start, end, .. } => {
                let elem_ty = self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .and_then(|(gid, margs)| {
                        matches!(
                            self.sema.generic_types[gid.0 as usize].name.as_str(),
                            "Range"
                                | "RangeInclusive"
                                | "RangeFrom"
                                | "RangeTo"
                                | "RangeToInclusive"
                        )
                        .then(|| match margs.first() {
                            Some(MonoArg::Type(t)) => Some(*t),
                            _ => None,
                        })
                        .flatten()
                    })
                    .unwrap_or(expected);
                start
                    .as_deref()
                    .and_then(|s| self.unwrap_var_use(s, name, elem_ty))
                    .or_else(|| {
                        end.as_deref()
                            .and_then(|e| self.unwrap_var_use(e, name, elem_ty))
                    })
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "map"
                && args.len() == 1
                && let ExprKind::Path { segs, .. } = &args[0].kind
                && segs.len() >= 2
                && segs[segs.len() - 2] == "Option"
                && segs.last().map(String::as_str) == Some("unwrap")
                && let TypeKind::Array { elem, len } = self.sema.types.get(expected).clone()
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(opt_elem) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                ) =>
            {
                let arr_opt = self.sema.types.intern_array(opt_elem, len);
                self.unwrap_var_use(receiver, name, arr_opt)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "take"
                && args.is_empty()
                && self.hint_target_gid == self.sema.core_option_gid()
                && self
                    .sema
                    .mono_type_origin
                    .get(&expected)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid()) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if args.is_empty()
                && !matches!(
                    method.as_str(),
                    "as_deref" | "as_deref_mut" | "as_ref" | "as_mut" | "take"
                )
                && (method == "clone"
                    || (self.sema.is_string_ty(expected)
                        && matches!(
                            method.as_str(),
                            "to_lowercase"
                                | "to_uppercase"
                                | "to_ascii_lowercase"
                                | "to_ascii_uppercase"
                        ))
                    || self
                        .sema
                        .get_inherent_method(expected, method)
                        .is_some_and(|fid| {
                            let sig = &self.sema.fn_sigs[fid.0 as usize];
                            sig.self_param.is_some() && sig.params.len() == 1 && sig.ret == expected
                        })
                    || self
                        .sema
                        .find_generic_impl_method(expected, method)
                        .is_some_and(|(_, imp_subst, fdecl, _, imp_mod, _)| {
                            fdecl.generics.is_empty()
                                && fdecl.params.len() == 1
                                && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && fdecl.ret.as_ref().is_some_and(|rt| {
                                    self.try_resolve_under(
                                        rt,
                                        imp_mod,
                                        Some(expected),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) == Some(expected)
                                })
                        })) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "copied" | "cloned") && args.is_empty() => {
                let inner_exp = if let Some((gid, margs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                    && matches!(
                        self.sema.generic_types[gid.0 as usize].name.as_str(),
                        "Copied" | "Cloned"
                    )
                    && let Some(&MonoArg::Type(it)) = margs.first()
                {
                    it
                } else {
                    expected
                };
                self.unwrap_var_use(receiver, name, inner_exp)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "clone" && args.is_empty() && !self.sema.types.is_unsized(expected) => {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_slice" | "as_mut_slice") && args.is_empty() => {
                let inner = self.sema.types.deref_inner(expected).unwrap_or(expected);
                if let TypeKind::Slice(elem) = self.sema.types.get(inner).clone()
                    && !self.sema.types.is_unsized(elem)
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                {
                    return Some(t);
                }
                self.unwrap_var_use(receiver, name, inner)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "as_deref" | "as_deref_mut")
                && args.is_empty()
                && let Some((ogid, omargs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(ogid) == self.sema.core_option_gid()
                && let Some(&MonoArg::Type(ref_ty)) = omargs.first()
                && let Some(deref_target) = self.sema.types.deref_inner(ref_ty)
                && let TypeKind::Slice(elem) = self.sema.types.get(deref_target).clone()
                && !self.sema.types.is_unsized(elem)
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(elem)],
                    expr.span,
                )
                && let Ok(opt_vty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(vty)],
                    expr.span,
                ) =>
            {
                self.unwrap_var_use(receiver, name, opt_vty)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "iter" | "iter_mut")
                && args.is_empty()
                && let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "SliceIter" | "SliceIterMut"
                )
                && let Some(&MonoArg::Type(elem)) = margs.first() =>
            {
                let sl = self.sema.types.intern_slice(elem);
                let sl_ref = self.sema.types.intern_ref(method == "iter_mut", sl);
                self.unwrap_var_use(receiver, name, sl_ref)
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "unwrap_or_else"
                    && args.len() == 1
                    && let ExprKind::Closure { body, .. } = &args[0].kind =>
            {
                self.unwrap_var_use(body, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "filter"
                    | "take"
                    | "skip"
                    | "rev"
                    | "cycle"
                    | "peekable"
                    | "fuse"
                    | "step_by"
                    | "inspect"
                    | "take_while"
                    | "skip_while"
            ) && !(method == "take" && args.is_empty()) =>
            {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into_iter" && args.is_empty() => {
                if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "VecIntoIter"
                    && let Some(&MonoArg::Type(elem)) = margs.first()
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return self.unwrap_var_use(receiver, name, vty);
                }
                if let Some(tgid) = self.hint_target_gid
                    && {
                        let base_gid = self.unwrap_generic_type_alias(tgid);
                        matches!(
                            self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                            "Option"
                                | "HashMap"
                                | "BTreeMap"
                                | "IndexMap"
                                | "HashSet"
                                | "BTreeSet"
                                | "VecDeque"
                                | "BinaryHeap"
                                | "IndexSet"
                                | "UnordSet"
                        )
                    }
                    && let Some(cty) = self.instantiate_collect_container(tgid, expected, expr.span)
                    && let Some(t) = self.unwrap_var_use(receiver, name, cty)
                {
                    return Some(t);
                }
                let exp_is_iter = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .is_some_and(|it| self.sema.type_implements_trait(expected, it));
                if exp_is_iter && self.hint_target_gid != self.sema.core_vec_gid() {
                    return None;
                }
                if let Some(vgid) = self.sema.core_vec_gid()
                    && !self.sema.types.is_unsized(expected)
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(expected)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, vty)
                {
                    return Some(t);
                }
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(method.as_str(), "get" | "get_mut")
                && args.len() == 1
                && is_var_path(receiver, name)
                && let Some(tgid) = self.hint_target_gid
                && let Some((exp_gid, exp_margs)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && Some(self.unwrap_generic_type_alias(exp_gid)) == self.sema.core_option_gid()
                && let Some(MonoArg::Type(val_ref_ty)) = exp_margs.first()
                && let Some(val_ty) = self.sema.types.deref_inner(*val_ref_ty)
                && !self.sema.types.is_unsized(val_ty)
                && let Some(raw_key_ty) = self.quick_infer_expr_ty(&args[0]) =>
            {
                let key_ty = self
                    .sema
                    .types
                    .deref_inner(raw_key_ty)
                    .unwrap_or(raw_key_ty);
                let eff_gid = self.unwrap_generic_type_alias(tgid);
                let map_name = self.sema.generic_types[eff_gid.0 as usize].name.as_str();
                if matches!(map_name, "HashMap" | "BTreeMap" | "IndexMap" | "UnordMap")
                    && !self.sema.types.is_unsized(key_ty)
                {
                    let (tmod, tgens) = {
                        let tpl = &self.sema.generic_types[tgid.0 as usize];
                        (tpl.mod_id, tpl.generics.clone())
                    };
                    let mut margs = vec![MonoArg::Type(key_ty), MonoArg::Type(val_ty)];
                    let mut ok = tgens.len() >= 2;
                    for gp in tgens.iter().skip(2) {
                        if let GenericParam::Type {
                            default: Some(def_te),
                            ..
                        } = gp
                            && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok
                        && let Ok(mt) = self
                            .sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                    {
                        return Some(mt);
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into"
                && args.is_empty()
                && let Some((gid, mono_args)) =
                    self.sema.mono_type_origin.get(&expected).cloned()
                && self.sema.generic_types[gid.0 as usize].name == "Poll"
                && let Some(&MonoArg::Type(inner)) = mono_args.first() =>
            {
                self.unwrap_var_use(receiver, name, inner)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into"
                && args.is_empty()
                && is_var_path(receiver, name)
                && !self.sema.types.is_numeric(expected)
                && self.hint_target_gid.is_none() =>
            {
                let from_tid = self.sema.core_trait_id("convert", "From");
                let cands = [
                    TY_U8, TY_U16, TY_U32, TY_U64, TY_U128, TY_USIZE, TY_I8, TY_I16, TY_I32,
                    TY_I64, TY_I128, TY_ISIZE,
                ];
                let mut matched: Option<TypeId> = None;
                for &ct in &cands {
                    if let Some(ftid) = from_tid
                        && self
                            .sema
                            .type_implements_trait_with_args(expected, ftid, &[ct])
                    {
                        if matched.is_some() {
                            matched = None;
                            break;
                        }
                        matched = Some(ct);
                    }
                }
                matched
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "into"
                && args.is_empty()
                && matches!(receiver.kind, ExprKind::Array(_))
                && expr_mentions_ident(receiver, name) =>
            {
                let from_tid = self.sema.core_trait_id("convert", "From")?;
                self.sema.sync_trait_impl_index();
                let cand_idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&from_tid)
                    .cloned()
                    .unwrap_or_default();
                for idx in cand_idxs {
                    let (imp_mod, imp_gens, imp_target, imp_targs) = {
                        let imp = &self.sema.trait_impls[idx];
                        let Some((_, ref ta)) = imp.block.trait_path else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            ta.clone(),
                        )
                    };
                    let Some(GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Array(elem_te, _),
                        ..
                    })) = imp_targs.first()
                    else {
                        continue;
                    };
                    let Some(isub) =
                        self.sema
                            .match_impl_target(&imp_gens, &imp_target, expected, imp_mod)
                    else {
                        continue;
                    };
                    if let Some(elem_ty) = self.try_resolve_under(
                        elem_te,
                        imp_mod,
                        Some(expected),
                        Some(&isub),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    ) {
                        let sl = self.sema.types.intern_slice(elem_ty);
                        if let Some(t) = self.unwrap_var_use(receiver, name, sl) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if args.is_empty()
                && (matches!(
                    method.as_str(),
                    "as_ref"
                        | "as_mut"
                        | "build"
                        | "into_inner"
                        | "into_boxed_slice"
                        | "into_vec"
                        | "get"
                        | "get_ref"
                        | "get_mut"
                ) || (!matches!(
                    method.as_str(),
                    "into" | "try_into" | "collect" | "clone" | "default"
                ) && self.sema.mono_type_origin.get(&expected).is_some_and(
                    |(g, _)| {
                        Some(*g) == self.sema.core_result_gid()
                            || Some(*g) == self.sema.core_option_gid()
                    },
                ))) =>
            {
                // `z.as_ref()` expecting `Option<&T>` -> `z` has type `Option<T>`.
                if (method == "as_ref" || method == "as_mut")
                    && let Some((gid, mono_args)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "Option"
                    && let Some(MonoArg::Type(inner_ref)) = mono_args.first()
                    && let Some(inner_t) = self.sema.types.deref_inner(*inner_ref)
                    && let Ok(opt_t) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(inner_t)],
                        expr.span,
                    )
                {
                    return self.unwrap_var_use(receiver, name, opt_t);
                }
                // Reverse-infer a generic builder receiver (e.g. `stream.build()` expecting
                // `RcVec<T>`, or `stream.as_mut()` expecting `RcVecMut<T>` -> `RcVecBuilder<T>`).
                self.sema.sync_generic_impl_index();
                let cand_gis: Vec<usize> = if let Some(tgid) = self.hint_target_gid {
                    self.sema
                        .generic_impl_by_gid_method
                        .get(&(tgid, method.clone()))
                        .map(|v| v.iter().map(|&(gi, _)| gi).collect())
                        .unwrap_or_default()
                } else {
                    self.sema
                        .generic_impl_method_index
                        .get(method)
                        .map(|v| v.iter().map(|&(gi, _)| gi).collect())
                        .unwrap_or_default()
                };
                let is_whitelisted = matches!(
                    method.as_str(),
                    "as_ref"
                        | "as_mut"
                        | "build"
                        | "into_inner"
                        | "into_boxed_slice"
                        | "into_vec"
                        | "get"
                        | "get_ref"
                        | "get_mut"
                );
                let mut uniq_recv: Option<TypeId> = None;
                let mut ambiguous = false;
                for idx in cand_gis {
                    let fdecl_opt =
                        self.sema.generic_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::Fn(f)
                                    if f.name == *method
                                        && !f.is_unsafe
                                        && f.generics.is_empty()
                                        && f.params.len() == 1
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        ) =>
                                {
                                    Some(f.ret.clone())
                                }
                                _ => None,
                            });
                    let Some(Some(ret_te)) = fdecl_opt else {
                        continue;
                    };
                    let imp_mod = self.sema.generic_impls[idx].mod_id;
                    let imp_gens = self.sema.generic_impls[idx].block.generics.clone();
                    let imp_target = self.sema.generic_impls[idx].block.target.clone();
                    if imp_gens.is_empty() {
                        continue;
                    }
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_te,
                        expected,
                        &imp_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        None,
                    );
                    if (!inf_types.is_empty() || !inf_consts.is_empty())
                        && !inf_types.values().any(|&ty| self.sema.types.is_unsized(ty))
                        && let Some(recv_ty) = self.try_resolve_under(
                            &imp_target,
                            imp_mod,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    {
                        if is_whitelisted {
                            if let Some(t) = self.unwrap_var_use(receiver, name, recv_ty) {
                                return Some(t);
                            }
                        } else if let Some(prev) = uniq_recv {
                            if prev != recv_ty {
                                ambiguous = true;
                                break;
                            }
                        } else {
                            uniq_recv = Some(recv_ty);
                        }
                    }
                }
                if !is_whitelisted
                    && !ambiguous
                    && let Some(recv_ty) = uniq_recv
                    && let Some(t) = self.unwrap_var_use(receiver, name, recv_ty)
                {
                    return Some(t);
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if self.hint_target_gid.is_some()
                || (!args.is_empty()
                    && self.sema.mono_type_origin.contains_key(&expected)
                    && args.iter().any(|a| expr_mentions_ident(a, name))) =>
            {
                if !args.is_empty()
                    && self.sema.mono_type_origin.contains_key(&expected)
                    && args.iter().any(|a| expr_mentions_ident(a, name))
                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                {
                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                        self.sema.find_generic_impl_method(rty, method)
                        && !fdecl.generics.is_empty()
                        && let Some(ret_te) = &fdecl.ret
                    {
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { pat, ty, .. }
                                    if !matches!(
                                        &pat.kind,
                                        PatKind::Ident { name: pn, .. } if pn == "self"
                                    ) =>
                                {
                                    Some(ty)
                                }
                                _ => None,
                            })
                            .collect();
                        if typed_params.len() == args.len() {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let (ret_mod, exp_ret_te) =
                                self.expand_type_alias_for_unify(fn_mod, ret_te.clone());
                            self.sema.push_subst(imp_subst.clone());
                            self.sema.unify_type_expr(
                                &exp_ret_te,
                                expected,
                                &fdecl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                ret_mod,
                                Some(rty),
                            );
                            self.sema.pop_subst();
                            if !inf_t.is_empty() || !inf_c.is_empty() {
                                for (a, pte) in args.iter().zip(typed_params.iter()) {
                                    if expr_mentions_ident(a, name)
                                        && let Some(pt) = self.try_resolve_under(
                                            pte,
                                            fn_mod,
                                            Some(rty),
                                            Some(&imp_subst),
                                            &inf_t,
                                            &inf_c,
                                        )
                                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                                    {
                                        return Some(t);
                                    }
                                }
                            }
                        }
                    }
                }
                let mut recv_base = receiver.as_ref();
                while let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                    expr: inner,
                } = &recv_base.kind
                {
                    recv_base = inner;
                }
                if !is_var_path(recv_base, name) {
                    return None;
                }
                let raw_tgid = self.hint_target_gid?;
                let tgid = self.unwrap_generic_type_alias(raw_tgid);
                self.sema.sync_trait_impl_index();
                let cand_idxs: Vec<usize> = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(tgid, method.clone()))
                    .cloned()
                    .unwrap_or_default();
                for idx in cand_idxs {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    if imp_gens.is_empty() {
                        continue;
                    }
                    let Some(tid) = self.sema.trait_impls[idx].trait_id else {
                        continue;
                    };
                    let trait_decl = self.sema.traits[tid.0 as usize].decl.clone();
                    let ret_te_opt = trait_decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f)
                            if f.name == *method
                                && matches!(f.params.first(), Some(FnParam::SelfParam { .. }))
                                && f.params.len() == args.len() + 1 =>
                        {
                            f.ret.clone()
                        }
                        _ => None,
                    });
                    let Some(ret_te) = ret_te_opt else {
                        continue;
                    };
                    // Map trait type parameter names to the impl's concrete trait args
                    // (e.g. `impl<X> Distribution<X> for Uniform<X>` -> `T => X`).
                    let mut mapped_ret = ret_te;
                    if let Some((_, ref imp_targs)) = self.sema.trait_impls[idx].block.trait_path
                        && let TypeExprKind::Path {
                            segs: rsegs,
                            args: rargs,
                        } = &mapped_ret.kind
                        && rsegs.len() == 1
                        && rargs.is_empty()
                    {
                        for (tgp, ita) in trait_decl.generics.iter().zip(imp_targs.iter()) {
                            if let (GenericParam::Type { name: tgn, .. }, GenericArg::Type(ite)) =
                                (tgp, ita)
                                && tgn == &rsegs[0]
                            {
                                mapped_ret = ite.clone();
                                break;
                            }
                        }
                    }
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &mapped_ret,
                        expected,
                        &imp_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        None,
                    );
                    if (!inf_types.is_empty() || !inf_consts.is_empty())
                        && !inf_types.values().any(|&ty| self.sema.types.is_unsized(ty))
                        && let Some(recv_ty) = self.try_resolve_under(
                            &imp_target,
                            imp_mod,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                        && let Some(t) = self.unwrap_var_use(receiver, name, recv_ty)
                    {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Block { block, .. } if block.stmts.is_empty() && block.tail.is_some() => {
                block
                    .tail
                    .as_deref()
                    .and_then(|t| self.unwrap_var_use(t, name, expected))
            }
            ExprKind::Tuple(es) => {
                if let TypeKind::Tuple(ts) = self.sema.types.get(expected).clone()
                    && es.len() == ts.elems.len()
                {
                    for (e, &et) in es.iter().zip(ts.elems.iter()) {
                        if let Some(t) = self.unwrap_var_use(e, name, et) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Array(es) => {
                let inner = self.sema.types.deref_inner(expected).unwrap_or(expected);
                if let TypeKind::Array { elem, .. } | TypeKind::Slice(elem) =
                    self.sema.types.get(inner).clone()
                {
                    for e in es {
                        if let Some(t) = self.unwrap_var_use(e, name, elem) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::StructLit {
                path, fields, base, ..
            } => {
                if let TypeKind::Struct(st) = self.sema.types.get(expected).clone() {
                    for (fname, fval) in fields {
                        if let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                } else if let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                    && let Some(vname) = path.last()
                    && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                {
                    for (fname, fval) in fields {
                        if let Some(fi) = v.fields.iter().find(|f| f.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                }
                base.as_deref()
                    .and_then(|b| self.unwrap_var_use(b, name, expected))
            }
            ExprKind::Call { callee, args } if !args.is_empty() => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    // General generic type constructor (e.g. `Ptr::from_inner(inner)` or
                    // `PrivateCrtPrime::new(p, dP, cpu_features)` expecting `Result<PrivateCrtPrime<P>, _>`).
                    let target_exp = if self.sema.mono_type_origin.contains_key(&expected)
                        && let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                        && let Some(ok_v) = et.variants.iter().find(|v| {
                            matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1
                        })
                        && segs.len() >= 2
                        && let Some(pgid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && self
                            .sema
                            .mono_type_origin
                            .get(&ok_v.fields[0].ty)
                            .is_some_and(|(og, _)| *og == self.unwrap_generic_type_alias(pgid))
                    {
                        ok_v.fields[0].ty
                    } else {
                        expected
                    };
                    if segs.len() >= 2
                        && let Some((egid, _)) =
                            self.sema.mono_type_origin.get(&target_exp).cloned()
                        && let Some(pgid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && self.unwrap_generic_type_alias(pgid) == egid
                        && let Some((_, imp, fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(egid, segs.last().unwrap())
                        && fdecl.params.len() == args.len()
                        && let Some(isub) = self.sema.match_impl_target(
                            &imp.block.generics,
                            &imp.block.target,
                            target_exp,
                            imp.mod_id,
                        )
                    {
                        for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                            if let FnParam::Typed { ty: p_te, .. } = fp
                                && let Some(p_ty) = self.try_resolve_under(
                                    p_te,
                                    imp.mod_id,
                                    Some(target_exp),
                                    Some(&isub),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                                && let Some(t) = self.unwrap_var_use(a, name, p_ty)
                            {
                                return Some(t);
                            }
                        }
                    }
                    if args.len() == 1 {
                        // Single-arg generic impl associated fn whose return type unifies with
                        // `expected` (e.g. `Box::into_raw(b: Box<T>) -> *mut T`,
                        // `Arc::into_raw(this: Arc<T>) -> *const T`).
                        if segs.len() >= 2
                            && let Some(raw_pgid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                            && let pgid = self.unwrap_generic_type_alias(raw_pgid)
                            && let Some((_, imp, fdecl, _)) = self
                                .sema
                                .find_generic_impl_for_type_template(pgid, segs.last().unwrap())
                            && fdecl.params.len() == 1
                            && let FnParam::Typed { ty: p0_te, .. } = &fdecl.params[0]
                            && let Some(ret_te) = &fdecl.ret
                            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                        {
                            let mut all_gens = imp.block.generics.clone();
                            all_gens.extend(fdecl.generics.iter().cloned());
                            let ret_rep =
                                super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                            self.sema.unify_type_expr(
                                &ret_rep, expected, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id,
                                None,
                            );
                            self.sema.subst_stack = saved_subst;
                            if (!inf_t.is_empty() || !inf_c.is_empty())
                                && self.try_resolve_under(
                                    &ret_rep, imp.mod_id, None, None, &inf_t, &inf_c,
                                ) == Some(expected)
                            {
                                let p0_rep = super::ast_util::replace_self_type_expr(
                                    p0_te,
                                    &imp.block.target,
                                );
                                if let Some(p0_ty) = self.try_resolve_under(
                                    &p0_rep, imp.mod_id, None, None, &inf_t, &inf_c,
                                ) && let Some(t) = self.unwrap_var_use(&args[0], name, p0_ty)
                                {
                                    return Some(t);
                                }
                            }
                        }
                        if segs.len() >= 2 && segs.last().map(String::as_str) == Some("new") {
                            if let Some(inner) = self
                                .sema
                                .box_inner_ty(expected)
                                .or_else(|| self.sema.rc_inner_ty(expected))
                            {
                                return self.unwrap_var_use(&args[0], name, inner);
                            }
                            if let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                                && self.sema.generic_types[gid.0 as usize].name
                                    == segs[segs.len() - 2]
                                && mono_args.len() == 1
                                && let MonoArg::Type(inner) = mono_args[0]
                            {
                                return self.unwrap_var_use(&args[0], name, inner);
                            }
                        }
                        if segs.last().map(String::as_str) == Some("Ready")
                            && let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                            && self.sema.generic_types[gid.0 as usize].name == "Poll"
                            && let Some(MonoArg::Type(inner)) = mono_args.first()
                        {
                            return self.unwrap_var_use(&args[0], name, *inner);
                        }
                        if segs.last().map(String::as_str) == Some("Some")
                            && let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                            && self.sema.generic_types[gid.0 as usize].name == "Option"
                            && let Some(MonoArg::Type(inner)) = mono_args.first()
                        {
                            return self.unwrap_var_use(&args[0], name, *inner);
                        }
                        if matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                            && let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                            && self.sema.generic_types[gid.0 as usize].name == "Result"
                        {
                            let idx = if segs.last().map(String::as_str) == Some("Ok") {
                                0
                            } else {
                                1
                            };
                            if let Some(MonoArg::Type(inner)) = mono_args.get(idx) {
                                return self.unwrap_var_use(&args[0], name, *inner);
                            }
                        }
                    }
                    // Unwrap generic free-function calls whose return type unifies with `expected`
                    // (e.g. `identity(u)`, `make_fixed_size(...)`, `core::slice::from_raw_parts(ptr, len)`).
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                        if tpl.decl.params.len() == args.len()
                            && let Some(ret_te) = &tpl.decl.ret
                            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                        {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                            self.sema.unify_type_expr(
                                ret_te,
                                expected,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                            self.sema.subst_stack = saved_subst;
                            if !inf_t.is_empty() || !inf_c.is_empty() {
                                for (p, a) in tpl.decl.params.iter().zip(args.iter()) {
                                    if let FnParam::Typed { ty: pte, .. } = p
                                        && expr_mentions_ident(a, name)
                                        && let Some(pt) = self.try_resolve_under(
                                            pte, tpl.mod_id, None, None, &inf_t, &inf_c,
                                        )
                                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                                    {
                                        return Some(t);
                                    }
                                }
                            }
                        }
                    }
                    // Unwrap UFCS trait associated fn calls returning `Self`
                    // (e.g. `FixedSizeEncoding::from_bytes(fixed) -> Self` where param is `&Self::ByteArray`).
                    if segs.len() >= 2
                        && let Some(tid) = self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let mname = segs.last().unwrap();
                        let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                        let matched_dm = self.sema.traits[tid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .find_map(|it| match it {
                                TraitItem::Fn(dm)
                                    if dm.name == *mname
                                        && dm.params.len() == args.len()
                                        && dm.generics.is_empty()
                                        && matches!(
                                            dm.ret.as_ref().map(|r| &r.kind),
                                            Some(TypeExprKind::Path { segs: rs, args: ra })
                                                if rs.len() == 1 && rs[0] == "Self" && ra.is_empty()
                                        ) =>
                                {
                                    Some(dm.clone())
                                }
                                _ => None,
                            });
                        if let Some(dm) = matched_dm {
                            let mut tsubst = SubstEnv::default();
                            tsubst
                                .trait_bound_args
                                .insert(String::from("Self"), vec![(tid, Vec::new())]);
                            for (p, a) in dm.params.iter().zip(args.iter()) {
                                if let FnParam::Typed { ty: pte, .. } = p
                                    && expr_mentions_ident(a, name)
                                    && let Some(pt) = self.try_resolve_under(
                                        pte,
                                        tr_mod,
                                        Some(expected),
                                        Some(&tsubst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                    && let Some(t) = self.unwrap_var_use(a, name, pt)
                                {
                                    return Some(t);
                                }
                            }
                        }
                    }
                    if let TypeKind::Enum(et) = self.sema.types.get(expected).clone() {
                        let matched_v = segs
                            .last()
                            .and_then(|vname| {
                                et.variants
                                    .iter()
                                    .find(|v| v.name == *vname && v.fields.len() == args.len())
                            })
                            .or_else(|| {
                                let vidx = self
                                    .sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .filter(|(ety, _)| *ety == expected)
                                    .map(|(_, idx)| idx)
                                    .or_else(|| {
                                        let (gid, idx) = self
                                            .sema
                                            .resolve_generic_enum_variant_path(segs, self.mod_id)?;
                                        let (egid, _) =
                                            self.sema.mono_type_origin.get(&expected)?;
                                        (*egid == gid).then_some(idx)
                                    })?;
                                et.variants
                                    .get(vidx)
                                    .filter(|v| v.fields.len() == args.len())
                            });
                        if let Some(v) = matched_v {
                            for (a, fi) in args.iter().zip(v.fields.iter()) {
                                if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                                    return Some(t);
                                }
                            }
                        }
                    }
                    if let TypeKind::Struct(st) = self.sema.types.get(expected).clone()
                        && st.fields.len() == args.len()
                        && st.fields.first().is_some_and(|f| f.name == "0")
                        && ((segs.len() == 1 && segs[0] == "Self")
                            || self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                == Some(expected)
                            || segs.last().is_some_and(|sname| {
                                st.name
                                    .split('<')
                                    .next()
                                    .and_then(|s| s.rsplit("::").next())
                                    == Some(sname.as_str())
                            }))
                    {
                        for (a, fi) in args.iter().zip(st.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                                return Some(t);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && let Some(fn_name) = segs.last()
                        && let Some((_idx, imp_subst, fdecl, _attrs, imp_mod, _file)) =
                            self.sema.find_generic_impl_method(expected, fn_name)
                        && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        if typed_params.len() == args.len() {
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if let Some(pty) = self.try_resolve_under(
                                    pte,
                                    imp_mod,
                                    Some(expected),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) && let Some(t) = self.unwrap_var_use(a, name, pty)
                                {
                                    return Some(t);
                                }
                            }
                        }
                    }
                }
                None
            }
            ExprKind::Block { block, .. } => {
                if let Some(tail) = block.tail.as_deref()
                    && (is_var_path(tail, "__v")
                        || is_var_path(tail, "__vec_lit")
                        || is_var_path(tail, "__vec_buf"))
                {
                    let elem = self.sema.vec_elem_ty(expected).unwrap_or(expected);
                    for st in &block.stmts {
                        match &st.kind {
                            StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind: ExprKind::MethodCall { method, args, .. },
                                        ..
                                    },
                                ..
                            } if method == "push" && args.len() == 1 => {
                                if let Some(t) = self.unwrap_var_use(&args[0], name, elem) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Let {
                                pat:
                                    Pat {
                                        kind: PatKind::Ident { name: lname, .. },
                                        ..
                                    },
                                init: Some(ie),
                                ..
                            } if lname == "__vec_val" => {
                                if let Some(t) = self.unwrap_var_use(ie, name, elem) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind: ExprKind::If { then_blk, .. },
                                        ..
                                    },
                                ..
                            } => {
                                for ist in &then_blk.stmts {
                                    if let StmtKind::Let {
                                        pat:
                                            Pat {
                                                kind: PatKind::Ident { name: lname, .. },
                                                ..
                                            },
                                        init: Some(ie),
                                        ..
                                    } = &ist.kind
                                        && lname == "__vec_val"
                                        && let Some(t) = self.unwrap_var_use(ie, name, elem)
                                    {
                                        return Some(t);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if block.stmts.is_empty()
                    && let Some(tail) = block.tail.as_deref()
                    && let Some(t) = self.unwrap_var_use(tail, name, expected)
                {
                    return Some(t);
                }
                if !block.stmts.is_empty()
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
                    let tname = &segs[0];
                    if tname == name {
                        return Some(expected);
                    }
                    for st in block.stmts.iter().rev() {
                        if let StmtKind::Let {
                            pat:
                                Pat {
                                    kind:
                                        PatKind::Ident {
                                            name: lname,
                                            subpat: None,
                                            ..
                                        },
                                    ..
                                },
                            init: Some(ie),
                            ..
                        } = &st.kind
                            && lname == tname
                        {
                            return self.unwrap_var_use(ie, name, expected);
                        }
                    }
                }
                self.ctor_hint_depth += 1;
                let res = self.scan_stmts_for_var_hint(
                    name,
                    &block.stmts,
                    block.tail.as_deref(),
                    Some(expected),
                );
                self.ctor_hint_depth -= 1;
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if is_var_path(scrutinee, name) {
                    let mut some_ty: Option<TypeId> = None;
                    let mut ok_ty: Option<TypeId> = None;
                    let mut err_ty: Option<TypeId> = None;
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                        {
                            let vname = path.last().map(String::as_str);
                            if vname == Some("Some") && some_ty.is_none() {
                                some_ty = self.unwrap_var_use(&arm.body, bname, expected);
                            } else if vname == Some("Ok") && ok_ty.is_none() {
                                ok_ty = self.unwrap_var_use(&arm.body, bname, expected);
                            } else if vname == Some("Err") && err_ty.is_none() {
                                err_ty = self.unwrap_var_use(&arm.body, bname, expected);
                            }
                        }
                    }
                    if let Some(st) = some_ty
                        && !self.sema.types.is_unsized(st)
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(st)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                    if (ok_ty.is_some() || err_ty.is_some())
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let (Some(ot), Some(et)) = (ok_ty, err_ty)
                        && !self.sema.types.is_unsized(ot)
                        && !self.sema.types.is_unsized(et)
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ot), MonoArg::Type(et)],
                            scrutinee.span,
                        )
                    {
                        return Some(rt);
                    }
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && path.len() >= 2
                            && let Some((egid, vidx)) = self
                                .sema
                                .resolve_generic_enum_variant_path(path, self.mod_id)
                            && let (tpl_mod, tpl_gens, vfields) = {
                                let tpl = &self.sema.generic_types[egid.0 as usize];
                                let vf = match &tpl.kind {
                                    crate::rust::sema::generics::GenericTypeKind::Enum(ed) => {
                                        ed.variants.get(vidx).and_then(|v| match &v.kind {
                                            StructKind::Tuple(tfs) => Some(tfs.clone()),
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                };
                                (tpl.mod_id, tpl.generics.clone(), vf)
                            }
                            && let Some(tfs) = vfields
                            && tfs.len() == elems.len()
                        {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            for (el, tf) in elems.iter().zip(tfs.iter()) {
                                if let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &el.kind
                                    && let Some(bt) =
                                        self.unwrap_var_use(&arm.body, bname, expected)
                                {
                                    self.sema.unify_type_expr(
                                        &tf.ty, bt, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod,
                                        None,
                                    );
                                }
                            }
                            let mut margs = Vec::with_capacity(tpl_gens.len());
                            let mut ok = !tpl_gens.is_empty();
                            for gp in &tpl_gens {
                                match gp {
                                    GenericParam::Type { name: gname, .. } => {
                                        if let Some(&ty) = inf_t.get(gname) {
                                            margs.push(MonoArg::Type(ty));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericParam::Const { name: gname, .. } => {
                                        if let Some(&(iv, _)) = inf_c.get(gname) {
                                            margs.push(MonoArg::Const(iv));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                            if ok
                                && let Ok(ety) = self.sema.instantiate_generic_type_mono(
                                    egid,
                                    margs,
                                    scrutinee.span,
                                )
                            {
                                return Some(ety);
                            }
                        }
                    }
                }
                let scrut_ty = self.quick_infer_expr_ty(scrutinee);
                for arm in arms {
                    if pat_binds_name(&arm.pat, name) {
                        continue;
                    }
                    let mark = self.hint_env.len();
                    if let Some(st) = scrut_ty {
                        self.push_pat_hint_bindings(&arm.pat, st, name);
                    }
                    let res = self.unwrap_var_use(&arm.body, name, expected);
                    self.hint_env.truncate(mark);
                    if let Some(t) = res {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                fn flatten_and<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
                    if let ExprKind::Binary {
                        op: BinOpKind::LogAnd,
                        lhs,
                        rhs,
                    } = &e.kind
                    {
                        flatten_and(lhs, out);
                        flatten_and(rhs, out);
                    } else {
                        out.push(e);
                    }
                }
                let mut conjuncts = Vec::new();
                flatten_and(cond, &mut conjuncts);
                for &conj in &conjuncts {
                    if let ExprKind::Let { pat, scrutinee } = &conj.kind
                        && is_var_path(scrutinee, name)
                        && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                        && elems.len() == 1
                        && path.last().map(String::as_str) == Some("Some")
                        && let PatKind::Ident {
                            name: bname,
                            by_ref,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                        && self.ctor_hint_depth < 6
                    {
                        self.ctor_hint_depth += 1;
                        let inner_ty = self.scan_stmts_for_var_hint(
                            bname,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            Some(expected),
                        );
                        self.ctor_hint_depth -= 1;
                        if let Some(it) = inner_ty {
                            let it = if *by_ref {
                                self.sema.types.deref_inner(it).unwrap_or(it)
                            } else {
                                it
                            };
                            if !self.sema.types.is_unsized(it)
                                && let Some(ogid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(it)],
                                    scrutinee.span,
                                )
                            {
                                return Some(ot);
                            }
                        }
                    }
                }
                let r = if !cond_let_binds_name(cond, name) {
                    if then_blk.stmts.is_empty()
                        && let Some(t) = then_blk.tail.as_deref()
                        && let Some(u) = self.unwrap_var_use(t, name, expected)
                    {
                        Some(u)
                    } else {
                        let mark = self.hint_env.len();
                        self.push_cond_let_bindings(cond, name);
                        self.ctor_hint_depth += 1;
                        let res = self.scan_stmts_for_var_hint(
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            Some(expected),
                        );
                        self.ctor_hint_depth -= 1;
                        self.hint_env.truncate(mark);
                        res
                    }
                } else {
                    None
                };
                r.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.unwrap_var_use(e, name, expected))
                })
            }
            ExprKind::IfLet {
                pat,
                then_blk,
                else_expr,
                ..
            } => {
                if !pat_binds_name(pat, name) {
                    self.ctor_hint_depth += 1;
                    let r = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        Some(expected),
                    );
                    self.ctor_hint_depth -= 1;
                    if r.is_some() {
                        return r;
                    }
                }
                else_expr
                    .as_deref()
                    .and_then(|e| self.unwrap_var_use(e, name, expected))
            }
            _ => None,
        }
    }

    pub(super) fn scan_stmts_for_var_hint(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        if self.ctor_hint_depth >= 8 {
            return None;
        }
        let mut shadowed = false;
        let mut shadow_limit = stmts.len();
        let mut last_mention_idx: Option<usize> = None;
        for (i, st) in stmts.iter().enumerate() {
            if stmt_mentions_ident(st, name) {
                last_mention_idx = Some(i);
            }
            if matches!(&st.kind, StmtKind::Let { pat, .. } if pat_binds_name(pat, name)) {
                shadowed = true;
                shadow_limit = i + 1;
                break;
            }
        }
        let tail_mentions = !shadowed && tail.is_some_and(|te| expr_mentions_ident(te, name));
        if last_mention_idx.is_none() && !tail_mentions {
            return None;
        }
        let scan_end = if tail_mentions {
            shadow_limit
        } else {
            last_mention_idx.unwrap() + 1
        };
        let env_mark = self.hint_env.len();
        self.hint_env.push((String::from(name), None));
        let tail_is_bare_into = tail.is_some_and(|te| {
            matches!(
                &te.kind,
                ExprKind::MethodCall { receiver, method, ty_args, args }
                    if method == "into"
                        && ty_args.is_empty()
                        && args.is_empty()
                        && is_var_path(receiver, name)
            )
        });
        if tail_mentions
            && !tail_is_bare_into
            && let Some(te) = tail
            && let Some(exp) = block_expected
            && exp != TY_UNIT
            && let Some(t) = self.unwrap_var_use(te, name, exp)
        {
            self.hint_env.truncate(env_mark);
            return Some(t);
        }
        if tail_mentions
            && block_expected.is_none()
            && self.is_inferring_ret
            && self.scopes.len() <= 2
            && let Some(item_ty) = self.rpit_iter_item
            && let Some(te) = tail
            && let ExprKind::Call { callee, args } = &te.kind
            && args.len() == 1
            && let ExprKind::Path { segs, .. } = &callee.kind
            && matches!(segs.last().map(String::as_str), Some("Some" | "once"))
            && let Some(t) = self.unwrap_var_use(&args[0], name, item_ty)
        {
            self.hint_env.truncate(env_mark);
            return Some(t);
        }
        let mut found = None;
        let mut unsized_fallback: Option<TypeId> = None;
        let mut push_untyped_fallback: Option<TypeId> = None;
        for (idx_s, st) in stmts[..scan_end].iter().enumerate() {
            let rem_s = &stmts[idx_s + 1..];
            match &st.kind {
                StmtKind::Let {
                    pat,
                    ty,
                    init,
                    else_blk,
                } => {
                    let init_mentions = init
                        .as_ref()
                        .is_some_and(|ie| expr_mentions_ident(ie, name));
                    let has_later = idx_s + 1 < scan_end || tail_mentions;
                    let binds_later = has_later
                        && !pat_binds_name(pat, name)
                        && pat_binds_any_mentioned(
                            pat,
                            &stmts[idx_s + 1..scan_end],
                            if tail_mentions { tail } else { None },
                        );
                    let ann = if init_mentions || binds_later {
                        ty.as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                    } else {
                        None
                    };
                    if init_mentions && let Some(ie) = init {
                        let mut as_chunks_hint: Option<TypeId> = None;
                        let eff_ann = ann.or_else(|| {
                            if let PatKind::Ident {
                                name: tname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            {
                                if let (Some(te), Some(exp)) = (tail, block_expected)
                                    && let Some(t) = self.unwrap_var_use(te, tname, exp)
                                {
                                    return Some(t);
                                }
                                if self.ctor_hint_depth < 4 {
                                    self.ctor_hint_depth += 1;
                                    let next_tgid =
                                        self.extract_unannotated_ctor_gid(ie).or_else(|| match &ie
                                            .kind
                                        {
                                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                                if let ExprKind::Path {
                                                    segs,
                                                    parent_ty_args,
                                                    ty_args,
                                                } = &callee.kind
                                                    && parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && segs.last().map(String::as_str)
                                                        == Some("Some")
                                                {
                                                    self.sema.core_option_gid()
                                                } else {
                                                    None
                                                }
                                            }
                                            ExprKind::Path {
                                                segs,
                                                parent_ty_args,
                                                ty_args,
                                            } if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.last().map(String::as_str)
                                                    == Some("None") =>
                                            {
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::MethodCall {
                                                receiver, method, ..
                                            } if is_var_path(receiver, name)
                                                && let Some(prev_g) = self.hint_target_gid
                                                && let eff_g =
                                                    self.unwrap_generic_type_alias(prev_g)
                                                && let Some((_, imp, fdecl, _)) = self
                                                    .sema
                                                    .find_generic_impl_for_type_template(
                                                        eff_g, method,
                                                    )
                                                && let Some(TypeExpr {
                                                    kind: TypeExprKind::Path { segs: rsegs, .. },
                                                    ..
                                                }) = &fdecl.ret =>
                                            {
                                                self.sema
                                                    .resolve_generic_type_path(rsegs, imp.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            }
                                            _ => None,
                                        });
                                    let saved_tgid =
                                        core::mem::replace(&mut self.hint_target_gid, next_tgid);
                                    let h = self.scan_stmts_for_var_hint(
                                        tname,
                                        rem_s,
                                        tail,
                                        block_expected,
                                    );
                                    self.hint_target_gid = saved_tgid;
                                    self.ctor_hint_depth -= 1;
                                    return h;
                                }
                            } else if let PatKind::Tuple { elems, .. } = &pat.kind
                                && !elems.is_empty()
                                && self.ctor_hint_depth < 4
                            {
                                let is_as_chunks = elems.len() == 2
                                    && matches!(
                                        &ie.kind,
                                        ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                        } if ty_args.is_empty()
                                            && args.is_empty()
                                            && is_var_path(receiver, name)
                                            && matches!(
                                                method.as_str(),
                                                "as_chunks"
                                                    | "as_chunks_mut"
                                                    | "as_rchunks"
                                                    | "as_rchunks_mut"
                                                    | "bp_as_chunks"
                                                    | "bp_as_chunks_mut"
                                                    | "bp_as_rchunks"
                                            )
                                    );
                                if is_as_chunks
                                    && let ExprKind::MethodCall { method, .. } = &ie.kind
                                {
                                    let is_rchunk = method.contains("rchunks");
                                    let is_mut_c = method.ends_with("_mut");
                                    let chunk_slot = if is_rchunk { 1 } else { 0 };
                                    if let PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    } = &elems[chunk_slot].kind
                                    {
                                        self.ctor_hint_depth += 1;
                                        let saved_tgid = self.hint_target_gid.take();
                                        let chunk_ty_opt = self.scan_stmts_for_var_hint(
                                            ename,
                                            rem_s,
                                            tail,
                                            block_expected,
                                        );
                                        self.hint_target_gid = saved_tgid;
                                        self.ctor_hint_depth -= 1;
                                        if let Some(chunk_ty) = chunk_ty_opt {
                                            let inner_sl = self
                                                .sema
                                                .types
                                                .deref_inner(chunk_ty)
                                                .unwrap_or(chunk_ty);
                                            if let TypeKind::Slice(arr_ty) =
                                                *self.sema.types.get(inner_sl)
                                                && let TypeKind::Array {
                                                    elem: base_elem, ..
                                                } = *self.sema.types.get(arr_ty)
                                            {
                                                let base_sl =
                                                    self.sema.types.intern_slice(base_elem);
                                                let base_ref =
                                                    self.sema.types.intern_ref(is_mut_c, base_sl);
                                                as_chunks_hint = Some(base_ref);
                                                return None;
                                            }
                                        }
                                    }
                                }
                                let is_split_at = matches!(
                                    &ie.kind,
                                    ExprKind::MethodCall { receiver, method, .. }
                                        if matches!(
                                            method.as_str(),
                                            "split_at"
                                                | "split_at_mut"
                                                | "split_at_unchecked"
                                                | "split_at_mut_unchecked"
                                        ) && is_var_path(receiver, name)
                                );
                                self.ctor_hint_depth += 1;
                                let saved_tgid = self.hint_target_gid.take();
                                let mut etys = Vec::with_capacity(elems.len());
                                let mut ok = true;
                                let mut split_hint: Option<TypeId> = None;
                                for el in elems {
                                    if let PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    } = &el.kind
                                        && let Some(et) = self.scan_stmts_for_var_hint(
                                            ename,
                                            rem_s,
                                            tail,
                                            block_expected,
                                        )
                                    {
                                        if is_split_at && split_hint.is_none() {
                                            let inner =
                                                self.sema.types.deref_inner(et).unwrap_or(et);
                                            if matches!(
                                                self.sema.types.get(inner),
                                                TypeKind::Slice(_)
                                            ) {
                                                split_hint = Some(inner);
                                            }
                                        }
                                        etys.push(et);
                                    } else {
                                        ok = false;
                                        if !is_split_at {
                                            break;
                                        }
                                    }
                                }
                                self.hint_target_gid = saved_tgid;
                                self.ctor_hint_depth -= 1;
                                if let Some(sh) = split_hint {
                                    if unsized_fallback.is_none() {
                                        unsized_fallback = Some(sh);
                                    }
                                    return None;
                                }
                                if ok {
                                    return Some(self.sema.types.intern_tuple(etys));
                                }
                            } else if let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                                && elems.len() == 1
                                && path.last().map(String::as_str) == Some("Some")
                                && let PatKind::Ident {
                                    name: bname,
                                    by_ref,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                                && self.ctor_hint_depth < 6
                            {
                                self.ctor_hint_depth += 1;
                                let saved_tgid = self.hint_target_gid.take();
                                let inner_ty = self.scan_stmts_for_var_hint(
                                    bname,
                                    rem_s,
                                    tail,
                                    block_expected,
                                );
                                self.hint_target_gid = saved_tgid;
                                self.ctor_hint_depth -= 1;
                                if let Some(it) = inner_ty {
                                    let it = if *by_ref {
                                        self.sema.types.deref_inner(it).unwrap_or(it)
                                    } else {
                                        it
                                    };
                                    if !self.sema.types.is_unsized(it)
                                        && let Some(ogid) = self.sema.core_option_gid()
                                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                            ogid,
                                            vec![MonoArg::Type(it)],
                                            ie.span,
                                        )
                                    {
                                        return Some(ot);
                                    }
                                }
                            }
                            None
                        });
                        if let Some(ch) = as_chunks_hint {
                            found = Some(ch);
                            break;
                        }
                        if let PatKind::Slice {
                            prefix,
                            rest: None,
                            suffix,
                        } = &pat.kind
                            && !prefix.is_empty()
                            && suffix.is_empty()
                            && let ExprKind::MethodCall {
                                receiver, method, ..
                            } = &ie.kind
                            && matches!(method.as_str(), "map" | "each_ref" | "each_mut")
                            && is_var_path(receiver, name)
                            && let Some(outer_ty) = self
                                .lookup_local(name)
                                .map(|(_, t)| t)
                                .or_else(|| self.hint_env.get(name).flatten())
                        {
                            let inner = self.sema.types.deref_inner(outer_ty).unwrap_or(outer_ty);
                            if let TypeKind::Slice(elem_ty) = *self.sema.types.get(inner) {
                                let arr_ty =
                                    self.sema.types.intern_array(elem_ty, prefix.len() as u64);
                                found = Some(self.sema.types.intern_ref(false, arr_ty));
                                break;
                            }
                        }
                        {
                            let closure_inner = match &ie.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                    expr: sub,
                                } => sub.as_ref(),
                                _ => ie,
                            };
                            if let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &closure_inner.kind
                                && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                                && expr_mentions_ident(cbody, name)
                                && let PatKind::Ident {
                                    name: cname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && cname != name
                                && cparams
                                    .iter()
                                    .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer))
                                && self.ctor_hint_depth < 3
                            {
                                self.ctor_hint_depth += 1;
                                let known_ph: Vec<Option<TypeId>> = cparams
                                    .iter()
                                    .map(|cp| {
                                        cp.ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                    })
                                    .collect();
                                let saved_kph = core::mem::replace(
                                    &mut self.closure_known_param_hints,
                                    known_ph,
                                );
                                let csig = self.infer_closure_sig_hint(cname, rem_s, tail, None);
                                self.closure_known_param_hints = saved_kph;
                                self.ctor_hint_depth -= 1;
                                if let Some((ps, _)) = csig {
                                    let cmark = self.hint_env.len();
                                    for (pi, cp) in cparams.iter().enumerate() {
                                        let pty = cp
                                            .ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| ps.get(pi).copied());
                                        if let Some(pt) = pty {
                                            self.push_pat_hint_bindings(&cp.pat, pt, name);
                                        }
                                    }
                                    let saved_inf_ret = self.is_inferring_ret;
                                    self.is_inferring_ret = true;
                                    let cres = self.scan_expr_for_var_hint(name, cbody);
                                    self.is_inferring_ret = saved_inf_ret;
                                    self.hint_env.truncate(cmark);
                                    if let Some(t) = cres {
                                        if self.sema.types.is_unsized(t) {
                                            unsized_fallback = unsized_fallback.or(Some(t));
                                        } else {
                                            found = Some(t);
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(at) = eff_ann
                            && let Some(t) = self.unwrap_var_use(ie, name, at)
                        {
                            if self.sema.types.is_unsized(t)
                                && !(self.hint_prefer_slice
                                    && matches!(self.sema.types.get(t), TypeKind::Slice(_)))
                            {
                                unsized_fallback = unsized_fallback.or(Some(t));
                            } else {
                                found = Some(t);
                                break;
                            }
                        }
                        if let Some(t) = self.scan_expr_for_var_hint(name, ie) {
                            if self.sema.types.is_unsized(t)
                                && !(self.hint_prefer_slice
                                    && matches!(self.sema.types.get(t), TypeKind::Slice(_)))
                            {
                                unsized_fallback = unsized_fallback.or(Some(t));
                            } else {
                                found = Some(t);
                                break;
                            }
                        }
                        // Generic struct binding whose generic param `D` is constrained by a
                        // subsequent method call (e.g. `let mut m = Machine { active: &mut active };
                        // m.push_root(&mut monitor)` where `push_root<M: Monitor<Data = D>>`).
                        if let ExprKind::StructLit { path, fields, .. } = &ie.kind
                            && let PatKind::Ident {
                                name: mname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && mname != name
                            && let Some(mgid) =
                                self.sema.resolve_generic_type_path(path, self.mod_id)
                            && let Some(t) = self.infer_var_from_generic_struct_let(
                                name, mname, mgid, fields, rem_s, tail,
                            )
                        {
                            if self.sema.types.is_unsized(t) {
                                unsized_fallback = unsized_fallback.or(Some(t));
                            } else {
                                found = Some(t);
                                break;
                            }
                        }
                        // Struct/tuple-struct destructuring binding of `name`:
                        // `let S { f } = name;` or `let &mut S { f } = name;` -> `name` is `S` / `&mut S`.
                        if ann.is_none()
                            && is_var_path(ie, name)
                            && let Some((ref_mut_opt, path)) = match &pat.kind {
                                PatKind::Struct { path, .. }
                                | PatKind::TupleStruct { path, .. } => {
                                    Some((None, path.as_slice()))
                                }
                                PatKind::Ref { mutable, inner } => match &inner.kind {
                                    PatKind::Struct { path, .. }
                                    | PatKind::TupleStruct { path, .. } => {
                                        Some((Some(*mutable), path.as_slice()))
                                    }
                                    _ => None,
                                },
                                _ => None,
                            }
                            && let Some(sty) =
                                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                        {
                            let res_ty = match ref_mut_opt {
                                Some(m) => self.sema.types.intern_ref(m, sty),
                                None => sty,
                            };
                            found = Some(res_ty);
                            break;
                        }
                        // Iterator local over an untyped range whose item type is constrained by
                        // downstream uses (e.g. `let candidates = (1..=3).filter(|&k| ... k == second);`).
                        if let PatKind::Ident {
                            name: it_name,
                            subpat: None,
                            ..
                        } = &pat.kind
                            && it_name != name
                            && let ExprKind::MethodCall {
                                receiver: it_recv,
                                method: it_m,
                                args: it_args,
                                ..
                            } = &ie.kind
                            && matches!(
                                it_m.as_str(),
                                "filter" | "map" | "flat_map" | "filter_map" | "inspect"
                            )
                            && it_args.len() == 1
                            && matches!(it_recv.kind, ExprKind::Range { .. })
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &it_args[0].kind
                            && cparams.len() == 1
                            && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                            && let Some(it_elem) = self.infer_iter_item_hint_from_uses(
                                it_name,
                                rem_s,
                                tail,
                                block_expected,
                            )
                        {
                            let pty = if matches!(it_m.as_str(), "filter" | "inspect") {
                                self.sema.types.intern_ref(false, it_elem)
                            } else {
                                it_elem
                            };
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&cparams[0].pat, pty, name);
                            let res = self.scan_expr_for_var_hint(name, cbody);
                            self.hint_env.truncate(mark);
                            if let Some(t) = res {
                                if self.sema.types.is_unsized(t) {
                                    unsized_fallback = unsized_fallback.or(Some(t));
                                } else {
                                    found = Some(t);
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(eb) = else_blk
                        && let Some(t) =
                            self.scan_stmts_for_var_hint(name, &eb.stmts, eb.tail.as_deref(), None)
                    {
                        if self.sema.types.is_unsized(t) {
                            unsized_fallback = unsized_fallback.or(Some(t));
                        } else {
                            found = Some(t);
                            break;
                        }
                    }
                    if pat_binds_name(pat, name) {
                        if ann.is_none()
                            && let Some(ie) = init
                            && expr_mentions_ident(ie, name)
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && bname == name
                            && self.ctor_hint_depth < 4
                        {
                            let prev_tgid = self.hint_target_gid.take();
                            self.ctor_hint_depth += 1;
                            let bty_hint =
                                self.scan_stmts_for_var_hint(bname, rem_s, tail, block_expected);
                            self.ctor_hint_depth -= 1;
                            self.hint_target_gid = prev_tgid;
                            if let Some(bt) = bty_hint
                                && let Some(t) = self.unwrap_var_use(ie, name, bt)
                            {
                                if self.sema.types.is_unsized(t) {
                                    unsized_fallback = unsized_fallback.or(Some(t));
                                } else {
                                    found = Some(t);
                                }
                            }
                        }
                        break;
                    }
                    if ann.is_none()
                        && let Some(ie) = init
                        && expr_mentions_ident(ie, name)
                        && self.ctor_hint_depth < 4
                    {
                        if let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &pat.kind
                            && bname != name
                        {
                            let prev_tgid = self.hint_target_gid.take();
                            self.ctor_hint_depth += 1;
                            let bty_hint =
                                self.scan_stmts_for_var_hint(bname, rem_s, tail, block_expected);
                            self.ctor_hint_depth -= 1;
                            self.hint_target_gid = prev_tgid;
                            if let Some(bt) = bty_hint
                                && let Some(t) = self.unwrap_var_use(ie, name, bt)
                            {
                                if self.sema.types.is_unsized(t) {
                                    unsized_fallback = unsized_fallback.or(Some(t));
                                } else {
                                    found = Some(t);
                                    break;
                                }
                            }
                        } else if let PatKind::Tuple { elems: pat_es, .. } = &pat.kind {
                            fn find_tuple_with_var<'a>(
                                e: &'a Expr,
                                name: &str,
                                arity: usize,
                            ) -> Option<&'a [Expr]> {
                                match &e.kind {
                                    ExprKind::Tuple(es)
                                        if es.len() == arity
                                            && es.iter().any(|x| expr_mentions_ident(x, name)) =>
                                    {
                                        Some(es.as_slice())
                                    }
                                    ExprKind::Block { block, .. } => block
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_tuple_with_var(t, name, arity)),
                                    ExprKind::Match { arms, .. } => arms
                                        .iter()
                                        .find_map(|a| find_tuple_with_var(&a.body, name, arity)),
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => then_blk
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_tuple_with_var(t, name, arity))
                                        .or_else(|| {
                                            else_expr
                                                .as_deref()
                                                .and_then(|ee| find_tuple_with_var(ee, name, arity))
                                        }),
                                    _ => None,
                                }
                            }
                            if let Some(init_es) = find_tuple_with_var(ie, name, pat_es.len()) {
                                for (pe, e) in pat_es.iter().zip(init_es.iter()) {
                                    if expr_mentions_ident(e, name)
                                        && let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &pe.kind
                                        && bname != name
                                    {
                                        let prev_tgid = self.hint_target_gid.take();
                                        self.ctor_hint_depth += 1;
                                        let bty_hint = self.scan_stmts_for_var_hint(
                                            bname,
                                            rem_s,
                                            tail,
                                            block_expected,
                                        );
                                        self.ctor_hint_depth -= 1;
                                        self.hint_target_gid = prev_tgid;
                                        if let Some(bt) = bty_hint
                                            && let Some(t) = self.unwrap_var_use(e, name, bt)
                                        {
                                            if self.sema.types.is_unsized(t) {
                                                unsized_fallback = unsized_fallback.or(Some(t));
                                            } else {
                                                found = Some(t);
                                                break;
                                            }
                                        }
                                    }
                                }
                                if found.is_some() {
                                    break;
                                }
                            }
                        }
                    }
                    if !binds_later {
                        continue;
                    }
                    let is_untyped_vec_block = |ie: &Expr| -> bool {
                        matches!(
                            &ie.kind,
                            ExprKind::Block { block, .. }
                                if block.tail.as_deref().is_some_and(|t| {
                                    is_var_path(t, "__v")
                                        || is_var_path(t, "__vec_lit")
                                        || is_var_path(t, "__vec_buf")
                                })
                        ) && super::ast_util::expr_has_untyped_num_lit(ie)
                    };
                    let bty_opt = ann
                        .or_else(|| {
                            init.as_ref()
                                .filter(|ie| !is_untyped_vec_block(ie))
                                .and_then(|ie| self.quick_infer_expr_ty(ie))
                        })
                        .or_else(|| {
                            let partial_te = ty.as_ref()?;
                            let ie = init.as_ref()?;
                            let TypeExprKind::Path { segs: tsegs, .. } = &partial_te.kind else {
                                return None;
                            };
                            let ExprKind::MethodCall {
                                receiver: crecv,
                                method: cm,
                                args: cargs,
                                ..
                            } = &ie.kind
                            else {
                                return None;
                            };
                            if cm != "collect" || !cargs.is_empty() {
                                return None;
                            }
                            let raw_gid =
                                self.sema.resolve_generic_type_path(tsegs, self.mod_id)?;
                            let elem_ty = self.infer_for_iter_elem_ty(crecv, false)?;
                            self.instantiate_collect_container(raw_gid, elem_ty, ie.span)
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let is_iter_adapter = match &ie.kind {
                                ExprKind::MethodCall { method, .. } => matches!(
                                    method.as_str(),
                                    "filter"
                                        | "map"
                                        | "flat_map"
                                        | "filter_map"
                                        | "skip"
                                        | "take"
                                        | "step_by"
                                        | "peekable"
                                        | "fuse"
                                        | "inspect"
                                        | "rev"
                                        | "enumerate"
                                        | "zip"
                                        | "chain"
                                        | "cloned"
                                        | "copied"
                                ),
                                ExprKind::Call { callee, .. } => matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(
                                            segs.last().map(String::as_str),
                                            Some("zip" | "once" | "repeat")
                                        )
                                ),
                                _ => false,
                            };
                            if !is_iter_adapter {
                                return None;
                            }
                            let elem_ty = self.infer_for_iter_elem_ty(ie, false)?;
                            if self.sema.types.is_unsized(elem_ty) {
                                return None;
                            }
                            let empty_gid = self.sema.resolve_generic_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("iter"),
                                    String::from("Empty"),
                                ],
                                self.mod_id,
                            )?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    empty_gid,
                                    vec![MonoArg::Type(elem_ty)],
                                    ie.span,
                                )
                                .ok()
                        })
                        .or_else(|| {
                            if let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                                && bname != name
                                && !self.hint_env.contains_key(bname)
                                && let Some(ie) = init
                                && (is_untyped_int_expr(ie)
                                    || is_untyped_float_expr(ie)
                                    || super::ast_util::is_bare_none_path(ie)
                                    || self.extract_unannotated_ctor_gid(ie).is_some())
                            {
                                if let (Some(te), Some(exp)) = (tail, block_expected)
                                    && let Some(t) = self.unwrap_var_use(te, bname, exp)
                                {
                                    return Some(t);
                                }
                                if self.ctor_hint_depth < 4
                                    && stmts_mention_both(
                                        &stmts[idx_s + 1..scan_end],
                                        if tail_mentions { tail } else { None },
                                        name,
                                        bname,
                                    )
                                {
                                    self.ctor_hint_depth += 1;
                                    let next_tgid =
                                        self.extract_unannotated_ctor_gid(ie).or_else(|| match &ie
                                            .kind
                                        {
                                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                                if let ExprKind::Path {
                                                    segs,
                                                    parent_ty_args,
                                                    ty_args,
                                                } = &callee.kind
                                                    && parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && segs.last().map(String::as_str)
                                                        == Some("Some")
                                                {
                                                    self.sema.core_option_gid()
                                                } else {
                                                    None
                                                }
                                            }
                                            ExprKind::Path {
                                                segs,
                                                parent_ty_args,
                                                ty_args,
                                            } if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.last().map(String::as_str)
                                                    == Some("None") =>
                                            {
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::MethodCall {
                                                receiver, method, ..
                                            } if is_var_path(receiver, name)
                                                && let Some(prev_g) = self.hint_target_gid
                                                && let eff_g =
                                                    self.unwrap_generic_type_alias(prev_g)
                                                && let Some((_, imp, fdecl, _)) = self
                                                    .sema
                                                    .find_generic_impl_for_type_template(
                                                        eff_g, method,
                                                    )
                                                && let Some(TypeExpr {
                                                    kind: TypeExprKind::Path { segs: rsegs, .. },
                                                    ..
                                                }) = &fdecl.ret =>
                                            {
                                                self.sema
                                                    .resolve_generic_type_path(rsegs, imp.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            }
                                            _ => None,
                                        });
                                    let saved_tgid =
                                        core::mem::replace(&mut self.hint_target_gid, next_tgid);
                                    let h = self.scan_stmts_for_var_hint(
                                        bname,
                                        rem_s,
                                        tail,
                                        block_expected,
                                    );
                                    self.hint_target_gid = saved_tgid;
                                    self.ctor_hint_depth -= 1;
                                    return h;
                                }
                            }
                            if let Some(ie) = init
                                && matches!(ie.kind, ExprKind::MethodCall { .. })
                                && let Some(elem_ty) = self.infer_for_iter_elem_ty(ie, false)
                                && !self.sema.types.is_unsized(elem_ty)
                                && let Some(vgid) = self.sema.core_vec_gid()
                            {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem_ty)],
                                        ie.span,
                                    )
                                    .ok();
                            }
                            None
                        });
                    if let Some(bty) = bty_opt {
                        self.push_pat_hint_bindings(pat, bty, name);
                    } else {
                        fn push_shadow_none(p: &Pat, skip: &str, out: &mut super::HintEnv) {
                            match &p.kind {
                                PatKind::Ident {
                                    name: bn, subpat, ..
                                } => {
                                    if bn != skip {
                                        out.push((bn.clone(), None));
                                    }
                                    if let Some(sp) = subpat {
                                        push_shadow_none(sp, skip, out);
                                    }
                                }
                                PatKind::Tuple { elems, .. }
                                | PatKind::TupleStruct { elems, .. } => {
                                    for e in elems {
                                        push_shadow_none(e, skip, out);
                                    }
                                }
                                PatKind::Struct { fields, .. } => {
                                    for f in fields {
                                        push_shadow_none(&f.pat, skip, out);
                                    }
                                }
                                PatKind::Ref { inner, .. } => push_shadow_none(inner, skip, out),
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        push_shadow_none(first, skip, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        push_shadow_none(pat, name, &mut self.hint_env);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let ExprKind::Assign { lhs, rhs } = &expr.kind
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &lhs.kind
                        && segs.len() == 1
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs[0] != name
                        && self.hint_env.get(&segs[0]).is_some_and(|t| t.is_none())
                        && let Some(rt) = self.quick_infer_expr_ty(rhs)
                    {
                        self.hint_env.set_latest(&segs[0], Some(rt));
                    }
                    if !expr_mentions_ident(expr, name) {
                        continue;
                    }
                    if let Some(t) = self.scan_expr_for_var_hint(name, expr) {
                        if self.sema.types.is_unsized(t) {
                            unsized_fallback = unsized_fallback.or(Some(t));
                        } else {
                            found = Some(t);
                            break;
                        }
                    }
                    if push_untyped_fallback.is_none()
                        && let ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } = &expr.kind
                        && method == "push"
                        && args.len() == 1
                        && is_var_path(receiver, name)
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        let et = if is_untyped_int_expr(&args[0]) {
                            Some(TY_I32)
                        } else if is_untyped_float_expr(&args[0]) {
                            Some(TY_F64)
                        } else {
                            None
                        };
                        if let Some(et) = et {
                            push_untyped_fallback = self
                                .sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                }
                StmtKind::Item(it) => match &it.kind {
                    ItemKind::Static(s) => {
                        if let Ok(sty) = self.sema.resolve_type(&s.ty, self.mod_id, self.self_ty)
                            && s.name != name
                        {
                            self.hint_env.push((s.name.clone(), Some(sty)));
                        }
                    }
                    ItemKind::Const(c) => {
                        if let Ok(cty) = self.sema.resolve_type(&c.ty, self.mod_id, self.self_ty)
                            && c.name != name
                        {
                            self.hint_env.push((c.name.clone(), Some(cty)));
                        }
                    }
                    ItemKind::Fn(f) if f.generics.is_empty() && f.name != name => {
                        let mut ptys = Vec::with_capacity(f.params.len());
                        let mut ok = true;
                        for p in &f.params {
                            if let FnParam::Typed { ty, .. } = p
                                && let Ok(pt) =
                                    self.sema.resolve_type(ty, self.mod_id, self.self_ty)
                            {
                                ptys.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            let rty = f
                                .ret
                                .as_ref()
                                .and_then(|rt| {
                                    self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()
                                })
                                .unwrap_or(TY_UNIT);
                            let fp = self.sema.types.intern_fn_ptr(FnPtrType {
                                params: ptys,
                                ret: rty,
                                is_c_abi: false,
                                is_variadic: f.is_variadic,
                            });
                            self.hint_env.push((f.name.clone(), Some(fp)));
                        }
                    }
                    ItemKind::ExternBlock(eb) => {
                        for eitem in &eb.items {
                            if let ItemKind::Fn(ef) = &eitem.kind
                                && ef.name != name
                            {
                                let mut ptys = Vec::with_capacity(ef.params.len());
                                let mut ok = true;
                                for p in &ef.params {
                                    if let FnParam::Typed { ty, .. } = p
                                        && let Ok(pt) =
                                            self.sema.resolve_type(ty, self.mod_id, self.self_ty)
                                    {
                                        ptys.push(pt);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                if ok {
                                    let rty = ef
                                        .ret
                                        .as_ref()
                                        .and_then(|rt| {
                                            self.sema
                                                .resolve_type(rt, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .unwrap_or(TY_UNIT);
                                    let fp = self.sema.types.intern_fn_ptr(FnPtrType {
                                        params: ptys,
                                        ret: rty,
                                        is_c_abi: true,
                                        is_variadic: ef.is_variadic,
                                    });
                                    self.hint_env.push((ef.name.clone(), Some(fp)));
                                }
                            }
                        }
                    }
                    _ => {}
                },
            }
        }
        if found.is_none()
            && !shadowed
            && let Some(te) = tail
        {
            if let Some(exp) = block_expected
                && let Some(t) = self.unwrap_var_use(te, name, exp)
            {
                found = Some(t);
            } else {
                found = self.scan_expr_for_var_hint(name, te);
            }
        }
        if found.is_none() {
            found = unsized_fallback.or(push_untyped_fallback);
        }
        // Tuple-field fallback: e.g. `let z0 = widening_mul_fixed(x0, y0); ... s1.borrowing_sub(&z0.1, c);`.
        if found.is_none() && self.ctor_hint_depth < 3 {
            fn field_idx_of(e: &Expr, var: &str) -> Option<(usize, bool)> {
                match &e.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => field_idx_of(inner, var).map(|(i, _)| (i, true)),
                    ExprKind::Field {
                        base,
                        field: FieldName::Index(i),
                    } if is_var_path(base, var) && (*i == 0 || *i == 1) => {
                        Some((*i as usize, false))
                    }
                    _ => None,
                }
            }
            let mut has_f0 = false;
            let mut has_f1 = false;
            fn scan_has_fields(e: &Expr, var: &str, f0: &mut bool, f1: &mut bool) {
                match &e.kind {
                    ExprKind::Field {
                        base,
                        field: FieldName::Index(i),
                    } if is_var_path(base, var) => {
                        if *i == 0 {
                            *f0 = true;
                        } else if *i == 1 {
                            *f1 = true;
                        }
                    }
                    ExprKind::Unary { expr, .. }
                    | ExprKind::Try(expr)
                    | ExprKind::Cast { expr, .. }
                    | ExprKind::Field { base: expr, .. } => scan_has_fields(expr, var, f0, f1),
                    ExprKind::Assign { lhs, rhs }
                    | ExprKind::CompoundAssign { lhs, rhs, .. }
                    | ExprKind::Binary { lhs, rhs, .. } => {
                        scan_has_fields(lhs, var, f0, f1);
                        scan_has_fields(rhs, var, f0, f1);
                    }
                    ExprKind::Call { callee, args } => {
                        scan_has_fields(callee, var, f0, f1);
                        for a in args {
                            scan_has_fields(a, var, f0, f1);
                        }
                    }
                    ExprKind::MethodCall { receiver, args, .. } => {
                        scan_has_fields(receiver, var, f0, f1);
                        for a in args {
                            scan_has_fields(a, var, f0, f1);
                        }
                    }
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        for x in es {
                            scan_has_fields(x, var, f0, f1);
                        }
                    }
                    _ => {}
                }
            }
            for st in &stmts[..scan_end] {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        scan_has_fields(expr, name, &mut has_f0, &mut has_f1)
                    }
                    StmtKind::Let { init: Some(ie), .. } => {
                        scan_has_fields(ie, name, &mut has_f0, &mut has_f1)
                    }
                    _ => {}
                }
            }
            if has_f0 && has_f1 {
                let mut slots: [Option<TypeId>; 2] = [None, None];
                self.ctor_hint_depth += 1;
                for _pass in 0..2 {
                    for (si, st) in stmts[..scan_end].iter().enumerate() {
                        match &st.kind {
                            StmtKind::Let {
                                pat:
                                    Pat {
                                        kind: PatKind::Tuple { elems, .. },
                                        ..
                                    },
                                init:
                                    Some(Expr {
                                        kind: ExprKind::Tuple(es),
                                        ..
                                    }),
                                ..
                            } if elems.len() == es.len() => {
                                for (ep, ie) in elems.iter().zip(es.iter()) {
                                    if let PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    } = &ep.kind
                                        && ename != name
                                    {
                                        if let Some((fi, false)) = field_idx_of(ie, name)
                                            && let Some(ft) = slots[fi]
                                        {
                                            self.hint_env.push((ename.clone(), Some(ft)));
                                        } else if self
                                            .hint_env
                                            .get(ename)
                                            .is_none_or(|t| t.is_none())
                                            && let Some(et) = self.scan_stmts_for_var_hint(
                                                ename,
                                                &stmts[si + 1..scan_end],
                                                tail,
                                                None,
                                            )
                                        {
                                            self.hint_env.push((ename.clone(), Some(et)));
                                        }
                                    }
                                }
                            }
                            StmtKind::Expr { expr, .. } => {
                                let mc = match &expr.kind {
                                    ExprKind::Assign { rhs, .. } => rhs.as_ref(),
                                    _ => expr,
                                };
                                if let ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    args,
                                    ..
                                } = &mc.kind
                                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                                    && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                        self.sema.find_generic_impl_method(rty, method)
                                {
                                    for (p, a) in fdecl.params.iter().skip(1).zip(args.iter()) {
                                        if let (FnParam::Typed { ty: pte, .. }, Some((fi, is_ref))) =
                                            (p, field_idx_of(a, name))
                                            && slots[fi].is_none()
                                            && let Some(pty) = self.try_resolve_under(
                                                pte,
                                                imp_mod,
                                                Some(rty),
                                                Some(&imp_subst),
                                                &BTreeMap::new(),
                                                &BTreeMap::new(),
                                            )
                                        {
                                            let fty = if is_ref {
                                                self.sema.types.deref_inner(pty).unwrap_or(pty)
                                            } else {
                                                pty
                                            };
                                            slots[fi] = Some(fty);
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    if slots[0].is_some() && slots[1].is_some() {
                        break;
                    }
                }
                self.ctor_hint_depth -= 1;
                if let (Some(t0), Some(t1)) = (slots[0], slots[1]) {
                    found = Some(self.sema.types.intern_tuple(vec![t0, t1]));
                }
            }
        }
        if found.is_none()
            && self
                .hint_target_gid
                .is_none_or(|g| Some(g) == self.sema.core_option_gid())
            && let Some(ogid) = self.sema.core_option_gid()
        {
            fn collect_either_assigns(
                this: &mut BodyChecker<'_>,
                name: &str,
                e: &Expr,
                either_gid: &mut Option<GenericTypeId>,
                left_ty: &mut Option<TypeId>,
                right_ty: &mut Option<TypeId>,
            ) {
                match &e.kind {
                    ExprKind::Assign { lhs, rhs } if is_var_path(lhs, name) => {
                        if let ExprKind::Call { callee, args } = &rhs.kind
                            && args.len() == 1
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                            && let ExprKind::Call {
                                callee: ec,
                                args: ea,
                            } = &args[0].kind
                            && ea.len() == 1
                            && let ExprKind::Path {
                                segs: esegs,
                                parent_ty_args: epta,
                                ty_args: eta,
                            } = &ec.kind
                            && epta.is_empty()
                            && eta.is_empty()
                            && let Some((egid, vidx)) = this
                                .sema
                                .resolve_generic_enum_variant_path(esegs, this.mod_id)
                            && this.sema.generic_types[egid.0 as usize].generics.len() == 2
                            && let Some(inner_t) = this.quick_infer_expr_ty(&ea[0])
                            && (either_gid.is_none() || *either_gid == Some(egid))
                        {
                            *either_gid = Some(egid);
                            if vidx == 0 && left_ty.is_none() {
                                *left_ty = Some(inner_t);
                            } else if vidx == 1 && right_ty.is_none() {
                                *right_ty = Some(inner_t);
                            }
                        }
                    }
                    ExprKind::Block { block, .. }
                    | ExprKind::Loop { body: block, .. }
                    | ExprKind::While { body: block, .. }
                    | ExprKind::For { body: block, .. } => {
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                        if let Some(ee) = else_expr {
                            collect_either_assigns(this, name, ee, either_gid, left_ty, right_ty);
                        }
                    }
                    ExprKind::IfLet {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } => {
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                        this.hint_env.truncate(mark);
                        if let Some(ee) = else_expr {
                            collect_either_assigns(this, name, ee, either_gid, left_ty, right_ty);
                        }
                    }
                    ExprKind::WhileLet {
                        pat,
                        scrutinee,
                        body,
                        ..
                    } => {
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &body.stmts,
                            body.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                        this.hint_env.truncate(mark);
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        let sty = this.quick_infer_expr_ty(scrutinee);
                        for arm in arms {
                            let mark = this.hint_env.len();
                            if let Some(st) = sty {
                                this.push_pat_hint_bindings(&arm.pat, st, name);
                            }
                            collect_either_assigns(
                                this, name, &arm.body, either_gid, left_ty, right_ty,
                            );
                            this.hint_env.truncate(mark);
                        }
                    }
                    _ => {}
                }
            }
            fn collect_either_assigns_stmts(
                this: &mut BodyChecker<'_>,
                name: &str,
                stmts: &[Stmt],
                tail: Option<&Expr>,
                either_gid: &mut Option<GenericTypeId>,
                left_ty: &mut Option<TypeId>,
                right_ty: &mut Option<TypeId>,
            ) {
                let mark = this.hint_env.len();
                for st in stmts {
                    match &st.kind {
                        StmtKind::Let {
                            pat,
                            ty,
                            init,
                            else_blk,
                        } => {
                            let bt = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|ie| this.quick_infer_expr_ty(ie))
                                });
                            if let Some(bt) = bt {
                                this.push_pat_hint_bindings(pat, bt, name);
                            }
                            if let Some(ie) = init {
                                collect_either_assigns(
                                    this, name, ie, either_gid, left_ty, right_ty,
                                );
                            }
                            if let Some(eb) = else_blk {
                                collect_either_assigns_stmts(
                                    this,
                                    name,
                                    &eb.stmts,
                                    eb.tail.as_deref(),
                                    either_gid,
                                    left_ty,
                                    right_ty,
                                );
                            }
                        }
                        StmtKind::Expr { expr, .. } => {
                            collect_either_assigns(this, name, expr, either_gid, left_ty, right_ty);
                        }
                        StmtKind::Item(_) => {}
                    }
                }
                if let Some(te) = tail {
                    collect_either_assigns(this, name, te, either_gid, left_ty, right_ty);
                }
                this.hint_env.truncate(mark);
            }
            let mut either_gid = None;
            let mut left_ty = None;
            let mut right_ty = None;
            collect_either_assigns_stmts(
                self,
                name,
                &stmts[..scan_end],
                if tail_mentions { tail } else { None },
                &mut either_gid,
                &mut left_ty,
                &mut right_ty,
            );
            if let (Some(egid), Some(lt), Some(rt)) = (either_gid, left_ty, right_ty)
                && let Ok(ety) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(lt), MonoArg::Type(rt)],
                    Span::default(),
                )
                && let Ok(oty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(ety)],
                    Span::default(),
                )
            {
                found = Some(oty);
            }
        }
        self.hint_env.truncate(env_mark);
        found
    }

    pub(in crate::rust::sema) fn push_pat_shadow_none(&mut self, pat: &Pat, skip_name: &str) {
        match &pat.kind {
            PatKind::Ident { name, subpat, .. } => {
                if name != skip_name {
                    self.hint_env.push((name.clone(), None));
                }
                if let Some(sp) = subpat {
                    self.push_pat_shadow_none(sp, skip_name);
                }
            }
            PatKind::Tuple { elems, .. } | PatKind::TupleStruct { elems, .. } => {
                for e in elems {
                    self.push_pat_shadow_none(e, skip_name);
                }
            }
            PatKind::Struct { fields, .. } => {
                for f in fields {
                    self.push_pat_shadow_none(&f.pat, skip_name);
                }
            }
            PatKind::Ref { inner, .. } => self.push_pat_shadow_none(inner, skip_name),
            PatKind::Slice {
                prefix,
                rest,
                suffix,
            } => {
                for p in prefix {
                    self.push_pat_shadow_none(p, skip_name);
                }
                if let Some(Some(rname)) = rest
                    && rname != skip_name
                {
                    self.hint_env.push((rname.clone(), None));
                }
                for s in suffix {
                    self.push_pat_shadow_none(s, skip_name);
                }
            }
            PatKind::Or(ps) => {
                if let Some(first) = ps.first() {
                    self.push_pat_shadow_none(first, skip_name);
                }
            }
            _ => {}
        }
    }

    pub(in crate::rust::sema) fn push_pat_hint_bindings(
        &mut self,
        pat: &Pat,
        sty: TypeId,
        skip_name: &str,
    ) {
        self.push_pat_hint_bindings_mode(pat, sty, skip_name, None);
    }

    fn push_pat_hint_bindings_mode(
        &mut self,
        pat: &Pat,
        sty: TypeId,
        skip_name: &str,
        ref_mode: Option<bool>,
    ) {
        let enter_ref = |mode: Option<bool>, is_mut: bool| -> Option<bool> {
            match (mode, is_mut) {
                (None, m) => Some(m),
                (Some(true), true) => Some(true),
                _ => Some(false),
            }
        };
        let mut cur_ty = sty;
        let mut cur_mode = ref_mode;
        let should_peel = !matches!(
            pat.kind,
            PatKind::Wildcard | PatKind::Ref { .. } | PatKind::Ident { subpat: None, .. }
        );
        if should_peel {
            while let TypeKind::Ref { mutable, inner } = self.sema.types.get(cur_ty).clone() {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                cur_mode = enter_ref(cur_mode, mutable);
                cur_ty = inner;
            }
        }
        match &pat.kind {
            PatKind::Ident {
                name,
                by_ref,
                is_mut,
                subpat,
            } => {
                let is_unit_variant_or_const = !*by_ref
                    && !*is_mut
                    && subpat.is_none()
                    && ({
                        let mut ety = cur_ty;
                        while let TypeKind::Ref { inner, .. } = *self.sema.types.get(ety) {
                            ety = inner;
                        }
                        matches!(
                            self.sema.types.get(ety),
                            TypeKind::Enum(et)
                                if et.variants.iter().any(|v| v.name == *name && v.fields.is_empty())
                        )
                    } || self
                        .sema
                        .resolve_const_path(core::slice::from_ref(name), self.mod_id, self.self_ty)
                        .is_some());
                if !is_unit_variant_or_const && name != skip_name {
                    if cur_ty == TY_NEVER {
                        self.hint_env.push((name.clone(), None));
                        return;
                    }
                    let eff_by_ref = if *by_ref {
                        true
                    } else if *is_mut {
                        false
                    } else {
                        cur_mode.is_some()
                    };
                    let eff_ref_mut = if *by_ref {
                        *is_mut
                    } else {
                        cur_mode == Some(true)
                    };
                    let bty = if eff_by_ref {
                        self.sema.types.intern_ref(eff_ref_mut, cur_ty)
                    } else {
                        cur_ty
                    };
                    self.hint_env.push((name.clone(), Some(bty)));
                }
                if let Some(sp) = subpat {
                    self.push_pat_hint_bindings_mode(sp, cur_ty, skip_name, cur_mode);
                }
            }
            PatKind::Tuple { elems, .. } => {
                if let TypeKind::Tuple(ts) = self.sema.types.get(cur_ty).clone() {
                    for (p, t) in elems.iter().zip(ts.elems.iter()) {
                        self.push_pat_hint_bindings_mode(p, *t, skip_name, cur_mode);
                    }
                }
            }
            PatKind::TupleStruct { path, elems, .. } => match self.sema.types.get(cur_ty).clone() {
                TypeKind::Enum(et) => {
                    if let Some(vname) = path.last()
                        && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                    {
                        for (p, fi) in elems.iter().zip(v.fields.iter()) {
                            self.push_pat_hint_bindings_mode(p, fi.ty, skip_name, cur_mode);
                        }
                    }
                }
                TypeKind::Struct(st) if st.is_tuple => {
                    for (p, fi) in elems.iter().zip(st.fields.iter()) {
                        self.push_pat_hint_bindings_mode(p, fi.ty, skip_name, cur_mode);
                    }
                }
                _ => {}
            },
            PatKind::Struct { path, fields, .. } => {
                let field_list: Option<Vec<(String, TypeId)>> =
                    match self.sema.types.get(cur_ty).clone() {
                        TypeKind::Struct(st) => {
                            Some(st.fields.iter().map(|f| (f.name.clone(), f.ty)).collect())
                        }
                        TypeKind::Enum(et) => path.last().and_then(|vname| {
                            et.variants
                                .iter()
                                .find(|v| v.name == *vname)
                                .map(|v| v.fields.iter().map(|f| (f.name.clone(), f.ty)).collect())
                        }),
                        _ => None,
                    };
                if let Some(flist) = field_list {
                    for pf in fields {
                        if let Some((_, fty)) = flist.iter().find(|(fnm, _)| fnm == &pf.name) {
                            self.push_pat_hint_bindings_mode(&pf.pat, *fty, skip_name, cur_mode);
                        }
                    }
                }
            }
            PatKind::Slice {
                prefix,
                rest,
                suffix,
            } => {
                let elem_and_mode = match self.sema.types.get(cur_ty).clone() {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some((elem, cur_mode)),
                    TypeKind::Ref { mutable, inner } => match self.sema.types.get(inner).clone() {
                        TypeKind::Slice(elem) => Some((elem, enter_ref(cur_mode, mutable))),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some((elem, emode)) = elem_and_mode {
                    for p in prefix {
                        self.push_pat_hint_bindings_mode(p, elem, skip_name, emode);
                    }
                    for p in suffix {
                        self.push_pat_hint_bindings_mode(p, elem, skip_name, emode);
                    }
                    if let Some(Some(bname)) = rest
                        && bname != skip_name
                    {
                        let sl = self.sema.types.intern_slice(elem);
                        let rty = self.sema.types.intern_ref(emode == Some(true), sl);
                        self.hint_env.push((bname.clone(), Some(rty)));
                    }
                }
            }
            PatKind::Or(pats) => {
                if let Some(first) = pats.first() {
                    self.push_pat_hint_bindings_mode(first, sty, skip_name, ref_mode);
                }
            }
            PatKind::Ref { inner, .. } => {
                if let TypeKind::Ref { inner: it, .. } = self.sema.types.get(sty).clone() {
                    self.push_pat_hint_bindings_mode(inner, it, skip_name, None);
                }
            }
            _ => {}
        }
    }

    fn scan_if_sibling_branch_hint(
        &mut self,
        name: &str,
        then_blk: &Block,
        else_expr: &Expr,
    ) -> Option<TypeId> {
        let match_branch_var = |e: &Expr| -> Option<usize> {
            let mut cur = e;
            let mut refs = 0usize;
            loop {
                match &cur.kind {
                    ExprKind::Block { block, .. } if block.tail.is_some() => {
                        cur = block.tail.as_deref().unwrap();
                    }
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => {
                        refs += 1;
                        cur = inner;
                    }
                    _ => break,
                }
            }
            if is_var_path(cur, name) {
                Some(refs)
            } else {
                None
            }
        };
        let peel = |this: &Self, mut ot: TypeId, refs: usize| -> Option<TypeId> {
            for _ in 0..refs {
                ot = this.sema.types.deref_inner(ot)?;
            }
            (!this.sema.types.is_unsized(ot)).then_some(ot)
        };
        if let Some(tail) = then_blk.tail.as_deref()
            && let Some(refs) = match_branch_var(tail)
            && let Some(ot) = self.quick_infer_expr_ty(else_expr)
            && let Some(res) = peel(self, ot, refs)
        {
            return Some(res);
        }
        if let Some(refs) = match_branch_var(else_expr)
            && let Some(tail) = then_blk.tail.as_deref()
            && let Some(ot) = self.quick_infer_expr_ty(tail)
            && let Some(res) = peel(self, ot, refs)
        {
            return Some(res);
        }
        None
    }

    pub(in crate::rust::sema) fn scan_expr_for_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                if is_var_path(lhs, name)
                    && !is_untyped_int_expr(rhs)
                    && !is_some_untyped_num(rhs)
                    && !expr_needs_inference_hint(rhs)
                    && let Some(t) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(t);
                }
                if is_var_path(lhs, name)
                    && let Some(cgid) = self.hint_target_gid
                    && let ExprKind::MethodCall {
                        receiver: crecv,
                        method: cm,
                        ty_args: cta,
                        args: cargs,
                    } = &rhs.kind
                    && cm == "collect"
                    && cta.is_empty()
                    && cargs.is_empty()
                    && let Some(elem_ty) = self.infer_for_iter_elem_ty(crecv, false)
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(elem_ty)],
                        rhs.span,
                    )
                {
                    return Some(cty);
                }
                if is_var_path(lhs, name)
                    && self.try_err_hint.is_none()
                    && self
                        .hint_target_gid
                        .is_none_or(|g| Some(g) == self.sema.core_result_gid())
                    && let ExprKind::Call { callee, args } = &rhs.kind
                    && args.len() == 1
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("Err")
                    && let Some(err_ty) = self.quick_infer_expr_ty(&args[0])
                    && let Some(rgid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(TY_UNIT), MonoArg::Type(err_ty)],
                        rhs.span,
                    )
                {
                    return Some(rt);
                }
                if is_var_path(lhs, name)
                    && self
                        .hint_target_gid
                        .is_none_or(|g| Some(g) == self.sema.core_result_gid())
                    && let Some(err_ty) = self.try_err_hint.or(self.provisional_result_err)
                    && let ExprKind::Call { callee, args } = &rhs.kind
                    && args.len() == 1
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("Ok")
                    && !is_untyped_int_expr(&args[0])
                    && !is_some_untyped_num(&args[0])
                    && let Some(ok_ty) = self.quick_infer_expr_ty(&args[0])
                    && !self.sema.types.is_unsized(ok_ty)
                    && let Some(rgid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                        rhs.span,
                    )
                {
                    return Some(rt);
                }
                if let ExprKind::Index { base, .. } = &lhs.kind
                    && is_var_path(base, name)
                    && !is_untyped_int_expr(rhs)
                {
                    let et_opt = self.quick_infer_expr_ty(rhs).or_else(|| {
                        if let ExprKind::Call { callee, args } = &rhs.kind
                            && args.len() == 1
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                            && let Some(inner_t) = self.quick_infer_expr_ty(&args[0])
                            && let Some(ogid) = self.sema.core_option_gid()
                        {
                            self.sema
                                .instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(inner_t)],
                                    rhs.span,
                                )
                                .ok()
                        } else {
                            None
                        }
                    });
                    if let Some(et) = et_opt {
                        if let Some(hgid) = self.hint_target_gid {
                            let eff_gid = self.unwrap_generic_type_alias(hgid);
                            let gs = &self.sema.generic_types[eff_gid.0 as usize].generics;
                            if gs.len() == 1
                                && matches!(gs[0], GenericParam::Type { .. })
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    eff_gid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                            {
                                return Some(vt);
                            }
                        }
                        return Some(self.sema.types.intern_slice(et));
                    }
                }
                if let Some(t) = self.scan_destr_assign_hint(lhs, rhs, name, false) {
                    return Some(t);
                }
                if expr_mentions_ident(rhs, name)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                    && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                if !matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                    let lhs_is_deref_var = matches!(
                        &lhs.kind,
                        ExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr,
                        } if is_var_path(expr, name)
                    );
                    let lhs_is_var = is_var_path(lhs, name) || lhs_is_deref_var;
                    if lhs_is_var
                        && !is_untyped_int_expr(rhs)
                        && let Some(t) = self.quick_infer_expr_ty(rhs)
                        && (self.sema.types.is_numeric(t)
                            || self.sema.mono_type_origin.get(&t).is_some_and(|&(g, _)| {
                                matches!(
                                    self.sema.generic_types[g.0 as usize].name.as_str(),
                                    "Wrapping" | "Saturating"
                                )
                            }))
                    {
                        if lhs_is_deref_var && self.hint_target_gid.is_none() {
                            return Some(self.sema.types.intern_ref(true, t));
                        }
                        return Some(t);
                    }
                    if expr_mentions_ident(rhs, name)
                        && let Some(lt) = self.quick_infer_expr_ty(lhs)
                        && self.sema.types.is_numeric(lt)
                        && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                    {
                        return Some(t);
                    }
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::Binary { op, lhs, rhs } => {
                if matches!(op, BinOpKind::LogAnd) {
                    if let Some(t) = self.scan_expr_for_var_hint(name, lhs) {
                        return Some(t);
                    }
                    if cond_let_binds_name(lhs, name) {
                        return None;
                    }
                    let mark = self.hint_env.len();
                    self.push_cond_let_bindings(lhs, name);
                    let res = self.scan_expr_for_var_hint(name, rhs);
                    self.hint_env.truncate(mark);
                    return res;
                }
                let lhs_has = expr_mentions_ident(lhs, name);
                let rhs_has = expr_mentions_ident(rhs, name);
                if !lhs_has && !rhs_has {
                    return None;
                }
                if !matches!(
                    op,
                    BinOpKind::Shl | BinOpKind::Shr | BinOpKind::LogAnd | BinOpKind::LogOr
                ) {
                    let is_arith_or_bit = matches!(
                        op,
                        BinOpKind::Add
                            | BinOpKind::Sub
                            | BinOpKind::Mul
                            | BinOpKind::Div
                            | BinOpKind::Rem
                            | BinOpKind::BitAnd
                            | BinOpKind::BitOr
                            | BinOpKind::BitXor
                    );
                    let is_eq_ne = matches!(op, BinOpKind::Eq | BinOpKind::Ne);
                    let has_hetero_peq = |this: &mut Self, ty: TypeId| -> bool {
                        if !is_eq_ne {
                            return false;
                        }
                        let base = this.sema.types.deref_inner(ty).unwrap_or(ty);
                        if !matches!(
                            this.sema.types.get(base),
                            TypeKind::Struct(_) | TypeKind::Enum(_)
                        ) {
                            return false;
                        }
                        let Some(peq_tid) = this.sema.core_trait_id("cmp", "PartialEq") else {
                            return false;
                        };
                        this.sema.sync_trait_impl_index();
                        let cands = this.sema.collect_trait_impl_candidates(peq_tid, base);
                        cands.into_iter().any(|idx| {
                            let imp = &this.sema.trait_impls[idx];
                            imp.block
                                .trait_path
                                .as_ref()
                                .is_some_and(|(_, ta)| !ta.is_empty())
                        })
                    };
                    if lhs_has
                        && !is_untyped_int_expr(rhs)
                        && !is_some_untyped_num(rhs)
                        && let Some(mut rt) = self.quick_infer_expr_ty(rhs)
                        && !has_hetero_peq(self, rt)
                    {
                        if is_arith_or_bit {
                            if let Some(inner) = self.sema.types.deref_inner(rt)
                                && self.sema.types.is_numeric(inner)
                            {
                                rt = inner;
                            }
                            if !self.sema.types.is_numeric(rt) {
                                rt = TY_UNIT;
                            }
                        }
                        if (!is_arith_or_bit || rt != TY_UNIT)
                            && let Some(t) = self.unwrap_var_use(lhs, name, rt)
                        {
                            return Some(t);
                        }
                    }
                    if rhs_has
                        && !is_untyped_int_expr(lhs)
                        && !is_some_untyped_num(lhs)
                        && let Some(mut lt) = self.quick_infer_expr_ty(lhs)
                        && !has_hetero_peq(self, lt)
                    {
                        if is_arith_or_bit {
                            if let Some(inner) = self.sema.types.deref_inner(lt)
                                && self.sema.types.is_numeric(inner)
                            {
                                lt = inner;
                            }
                            if !self.sema.types.is_numeric(lt) {
                                let op_trait = match op {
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
                                let mut unique_num: Option<TypeId> = None;
                                let mut ambiguous_num = false;
                                let mut unique_any: Option<TypeId> = None;
                                let mut ambiguous_any = false;
                                if let Some(tname) = op_trait
                                    && let Some(tid) = self.sema.core_trait_id("ops", tname)
                                {
                                    let base = self.sema.types.deref_inner(lt).unwrap_or(lt);
                                    self.sema.sync_trait_impl_index();
                                    let cands = self.sema.collect_trait_impl_candidates(tid, base);
                                    for idx in cands {
                                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                                        let imp_tid = self.sema.trait_impls[idx].trait_id;
                                        let imp_resolved =
                                            self.sema.trait_impls[idx].resolved_target;
                                        let block =
                                            alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                                        let subst_opt = if block.generics.is_empty() {
                                            if imp_resolved.is_none_or(|rt| rt == base) {
                                                Some(SubstEnv::default())
                                            } else {
                                                None
                                            }
                                        } else {
                                            let trait_args = block
                                                .trait_path
                                                .as_ref()
                                                .map_or(&[][..], |(_, a)| a.as_slice());
                                            self.sema
                                                .match_impl_target_with_trait_args_where(
                                                    &block.generics,
                                                    &block.target,
                                                    base,
                                                    imp_tid,
                                                    trait_args,
                                                    &[],
                                                    &block.where_assoc_bounds,
                                                    &block.where_trait_bounds,
                                                    imp_mod,
                                                    false,
                                                )
                                                .filter(|s| {
                                                    self.sema.satisfies_subst_bounds(
                                                        s,
                                                        &block.generics,
                                                        imp_mod,
                                                        1,
                                                    ) && self.sema.satisfies_where_trait_bounds(
                                                        s,
                                                        &block.where_trait_bounds,
                                                        imp_mod,
                                                        Some(base),
                                                        1,
                                                    )
                                                })
                                        };
                                        let Some(subst) = subst_opt else {
                                            continue;
                                        };
                                        let rty_opt = match block
                                            .trait_path
                                            .as_ref()
                                            .and_then(|(_, ta)| ta.first())
                                        {
                                            Some(GenericArg::Type(rhs_te)) => {
                                                let pushed = !subst.types.is_empty()
                                                    || !subst.consts.is_empty();
                                                if pushed {
                                                    self.sema.push_subst(subst);
                                                }
                                                let res = self
                                                    .sema
                                                    .resolve_type(rhs_te, imp_mod, Some(base))
                                                    .ok();
                                                if pushed {
                                                    self.sema.pop_subst();
                                                }
                                                res
                                            }
                                            None => Some(base),
                                            _ => None,
                                        };
                                        if let Some(rty) = rty_opt
                                            && rty != TY_UNIT
                                        {
                                            if unique_any.is_some_and(|prev| prev != rty) {
                                                ambiguous_any = true;
                                            } else {
                                                unique_any = Some(rty);
                                            }
                                            if self.sema.types.is_numeric(rty) {
                                                if unique_num.is_some_and(|prev| prev != rty) {
                                                    ambiguous_num = true;
                                                } else {
                                                    unique_num = Some(rty);
                                                }
                                            }
                                        }
                                    }
                                }
                                lt = if !ambiguous_any {
                                    unique_any.unwrap_or(TY_UNIT)
                                } else if !ambiguous_num {
                                    unique_num.unwrap_or(TY_UNIT)
                                } else {
                                    TY_UNIT
                                };
                            }
                        }
                        if (!is_arith_or_bit || lt != TY_UNIT)
                            && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                        {
                            return Some(t);
                        }
                    }
                }
                if lhs_has && let Some(t) = self.scan_expr_for_var_hint(name, lhs) {
                    return Some(t);
                }
                if rhs_has {
                    self.scan_expr_for_var_hint(name, rhs)
                } else {
                    None
                }
            }
            ExprKind::AssertEq { lhs, rhs, .. } => {
                let lhs_has = expr_mentions_ident(lhs, name);
                let rhs_has = expr_mentions_ident(rhs, name);
                if !lhs_has && !rhs_has {
                    return None;
                }
                let is_untyped_vec = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Block { block, .. }
                            if block.tail.as_deref().is_some_and(|t| {
                                is_var_path(t, "__v")
                                    || is_var_path(t, "__vec_lit")
                                    || is_var_path(t, "__vec_buf")
                            })
                    ) && super::ast_util::expr_has_untyped_num_lit(e)
                };
                if lhs_has
                    && !is_untyped_int_expr(rhs)
                    && !is_untyped_vec(rhs)
                    && let Some(rt) = self.quick_infer_expr_ty(rhs)
                {
                    if let Some(t) = self.unwrap_var_use(lhs, name, rt) {
                        return Some(t);
                    }
                    if let Some(elem) = self.sema.vec_elem_ty(rt) {
                        let sl = self.sema.types.intern_slice(elem);
                        let sl_ref = self.sema.types.intern_ref(false, sl);
                        if let Some(t) = self.unwrap_var_use(lhs, name, sl_ref) {
                            return Some(t);
                        }
                    }
                }
                if rhs_has
                    && !is_untyped_int_expr(lhs)
                    && !is_untyped_vec(lhs)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                {
                    if let Some(t) = self.unwrap_var_use(rhs, name, lt) {
                        return Some(t);
                    }
                    if let Some(elem) = self.sema.vec_elem_ty(lt) {
                        let sl = self.sema.types.intern_slice(elem);
                        let sl_ref = self.sema.types.intern_ref(false, sl);
                        if let Some(t) = self.unwrap_var_use(rhs, name, sl_ref) {
                            return Some(t);
                        }
                    }
                }
                if lhs_has && let Some(t) = self.scan_expr_for_var_hint(name, lhs) {
                    return Some(t);
                }
                if rhs_has {
                    self.scan_expr_for_var_hint(name, rhs)
                } else {
                    None
                }
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Cast { expr: inner, .. }
            | ExprKind::Field { base: inner, .. }
            | ExprKind::Try(inner) => self.scan_expr_for_var_hint(name, inner),
            ExprKind::Return { value: Some(v) } => {
                if !self.is_inferring_ret
                    && let Some(t) = self.unwrap_var_use(v, name, self.ret_ty)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, v)
            }
            ExprKind::StructLit {
                path, fields, base, ..
            } => {
                if let Some(st_ty) = self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                {
                    for (fname, fval) in fields {
                        if let Some(fi) = st.fields.iter().find(|sf| sf.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                } else if let Some((et_ty, vidx)) =
                    self.sema
                        .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                    && let TypeKind::Enum(et) = self.sema.types.get(et_ty).clone()
                    && let Some(v) = et.variants.get(vidx)
                {
                    for (fname, fval) in fields {
                        if let Some(fi) = v.fields.iter().find(|sf| sf.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                } else if let Some(gid) = self.sema.resolve_generic_type_path(path, self.mod_id) {
                    let gid = self.unwrap_generic_type_alias(gid);
                    let tpl_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    let tpl_gens = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let sfields = match &self.sema.generic_types[gid.0 as usize].kind {
                        GenericTypeKind::Struct(sd) => match &sd.kind {
                            StructKind::Named(fs) => Some(fs.clone()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(sfields) = sfields {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        if !tpl_gens.is_empty() {
                            for (fname, fval) in fields {
                                if !expr_mentions_ident(fval, name)
                                    && let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                                    && let Some(aty) = self.quick_infer_expr_ty(fval)
                                {
                                    self.sema.unify_type_expr(
                                        &sf.ty, aty, &tpl_gens, &mut inf_t, &mut inf_c, tpl_mod,
                                        None,
                                    );
                                }
                            }
                            if !inf_t.is_empty() {
                                self.sema.deduce_assoc_bounds(
                                    &tpl_gens, tpl_mod, &mut inf_t, &mut inf_c,
                                );
                            }
                        }
                        let mut subst = SubstEnv {
                            types: inf_t,
                            consts: inf_c,
                            ..SubstEnv::default()
                        };
                        if !tpl_gens.is_empty() && !subst.types.is_empty() {
                            self.sema.bind_generic_trait_bound_args(
                                &tpl_gens, tpl_mod, None, &mut subst,
                            );
                        }
                        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                        if !subst.types.is_empty() || !subst.consts.is_empty() {
                            self.sema.subst_stack.push(subst.clone());
                        }
                        for (fname, fval) in fields {
                            if let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                                && !type_expr_has_infer(&sf.ty)
                                && let Ok(fty) = self.sema.resolve_type(&sf.ty, tpl_mod, None)
                            {
                                self.sema.subst_stack = saved_subst.clone();
                                if let Some(t) = self.unwrap_var_use(fval, name, fty) {
                                    return Some(t);
                                }
                                self.sema.subst_stack.clear();
                                if !subst.types.is_empty() || !subst.consts.is_empty() {
                                    self.sema.subst_stack.push(subst.clone());
                                }
                            }
                        }
                        self.sema.subst_stack = saved_subst;
                    }
                }
                for (_, fval) in fields {
                    if let Some(t) = self.scan_expr_for_var_hint(name, fval) {
                        return Some(t);
                    }
                }
                base.as_deref()
                    .and_then(|b| self.scan_expr_for_var_hint(name, b))
            }
            ExprKind::Block { block, .. }
            | ExprKind::TryBlock { body: block, .. }
            | ExprKind::Loop { body: block, .. } => {
                self.scan_stmts_for_var_hint(name, &block.stmts, block.tail.as_deref(), None)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                if is_var_path(cond, name) {
                    return Some(TY_BOOL);
                }
                {
                    fn flatten_log_and<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
                        if let ExprKind::Binary {
                            op: BinOpKind::LogAnd,
                            lhs,
                            rhs,
                        } = &e.kind
                        {
                            flatten_log_and(lhs, out);
                            flatten_log_and(rhs, out);
                        } else {
                            out.push(e);
                        }
                    }
                    let mut conjuncts = Vec::new();
                    flatten_log_and(cond, &mut conjuncts);
                    let chain_mark = self.hint_env.len();
                    let mut chain_hint: Option<TypeId> = None;
                    for (ci, &conj) in conjuncts.iter().enumerate() {
                        if let ExprKind::Let { pat, scrutinee } = &conj.kind
                            && is_var_path(scrutinee, name)
                            && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                            && elems.len() == 1
                            && matches!(
                                path.last().map(String::as_str),
                                Some("Some" | "Ok" | "Err")
                            )
                            && let PatKind::Ident {
                                name: bname,
                                by_ref,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                        {
                            let mut inner_ty = None;
                            let sub_mark = self.hint_env.len();
                            for &next_c in &conjuncts[ci + 1..] {
                                if let Some(t) = self.scan_expr_for_var_hint(bname, next_c) {
                                    inner_ty = Some(t);
                                    break;
                                }
                                if cond_let_binds_name(next_c, bname) {
                                    break;
                                }
                                self.push_cond_let_bindings(next_c, bname);
                            }
                            if inner_ty.is_none()
                                && !conjuncts[ci + 1..]
                                    .iter()
                                    .any(|c| cond_let_binds_name(c, bname))
                            {
                                inner_ty = self.scan_stmts_for_var_hint(
                                    bname,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    None,
                                );
                            }
                            self.hint_env.truncate(sub_mark);
                            let inner_ty = inner_ty.map(|t| {
                                if *by_ref {
                                    self.sema.types.deref_inner(t).unwrap_or(t)
                                } else {
                                    t
                                }
                            });
                            if let Some(inner_ty) = inner_ty
                                && !self.sema.types.is_unsized(inner_ty)
                            {
                                match path.last().map(String::as_str) {
                                    Some("Some") => {
                                        if let Some(ogid) = self.sema.core_option_gid()
                                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                                ogid,
                                                vec![MonoArg::Type(inner_ty)],
                                                scrutinee.span,
                                            )
                                        {
                                            chain_hint = Some(ot);
                                            break;
                                        }
                                    }
                                    Some("Ok") => {
                                        if let Some(rgid) = self.sema.core_result_gid() {
                                            let err_ty = if let TypeKind::Enum(ret_et) =
                                                self.sema.types.get(self.ret_ty).clone()
                                                && let Some(ev) = ret_et.variants.iter().find(|v| {
                                                    v.name == "Err" && v.fields.len() == 1
                                                }) {
                                                ev.fields[0].ty
                                            } else {
                                                TY_UNIT
                                            };
                                            if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                                rgid,
                                                vec![
                                                    MonoArg::Type(inner_ty),
                                                    MonoArg::Type(err_ty),
                                                ],
                                                scrutinee.span,
                                            ) {
                                                chain_hint = Some(rt);
                                                break;
                                            }
                                        }
                                    }
                                    Some("Err") => {
                                        if let Some(rgid) = self.sema.core_result_gid()
                                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                                rgid,
                                                vec![
                                                    MonoArg::Type(TY_UNIT),
                                                    MonoArg::Type(inner_ty),
                                                ],
                                                scrutinee.span,
                                            )
                                        {
                                            chain_hint = Some(rt);
                                            break;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if cond_let_binds_name(conj, name) {
                            break;
                        }
                        self.push_cond_let_bindings(conj, name);
                    }
                    self.hint_env.truncate(chain_mark);
                    if let Some(ch) = chain_hint {
                        return Some(ch);
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, cond) {
                    return Some(t);
                }
                let res = if cond_let_binds_name(cond, name) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    self.push_cond_let_bindings(cond, name);
                    let r = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    );
                    self.hint_env.truncate(mark);
                    r
                };
                let res = res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_var_hint(name, e))
                });
                if let Some(rt) = res
                    && !self.sema.types.is_unsized(rt)
                {
                    return Some(rt);
                }
                if let Some(ee) = else_expr.as_deref()
                    && let Some(sib) = self.scan_if_sibling_branch_hint(name, then_blk, ee)
                {
                    return Some(sib);
                }
                res
            }
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                if is_var_path(scrutinee, name) {
                    if let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                        && elems.len() == 1
                        && matches!(path.last().map(String::as_str), Some("Some" | "Ok" | "Err"))
                    {
                        let inner_ty = match &elems[0].kind {
                            PatKind::Ident {
                                name: bname,
                                by_ref,
                                subpat: None,
                                ..
                            } => self
                                .scan_stmts_for_var_hint(
                                    bname,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    None,
                                )
                                .map(|t| {
                                    if *by_ref {
                                        self.sema.types.deref_inner(t).unwrap_or(t)
                                    } else {
                                        t
                                    }
                                }),
                            PatKind::TupleStruct {
                                path: ipath,
                                elems: ielems,
                                ..
                            } => {
                                let base_ty = self
                                    .sema
                                    .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(
                                            ipath,
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                    });
                                base_ty.map(|ty| {
                                    let v_fields: Option<Vec<TypeId>> =
                                        match self.sema.types.get(ty).clone() {
                                            TypeKind::Enum(et) => ipath.last().and_then(|vn| {
                                                et.variants.iter().find(|v| v.name == *vn).map(
                                                    |v| v.fields.iter().map(|f| f.ty).collect(),
                                                )
                                            }),
                                            TypeKind::Struct(st) if st.is_tuple => {
                                                Some(st.fields.iter().map(|f| f.ty).collect())
                                            }
                                            _ => None,
                                        };
                                    if let Some(vfs) = v_fields {
                                        for (ep, &fty) in ielems.iter().zip(vfs.iter()) {
                                            if let PatKind::Ident {
                                                name: bname,
                                                subpat: None,
                                                ..
                                            } = &ep.kind
                                                && !matches!(
                                                    self.sema.types.get(fty),
                                                    TypeKind::Ref { .. }
                                                )
                                                && let Some(bt) = self.scan_stmts_for_var_hint(
                                                    bname,
                                                    &then_blk.stmts,
                                                    then_blk.tail.as_deref(),
                                                    None,
                                                )
                                                && let TypeKind::Ref { mutable, inner } =
                                                    self.sema.types.get(bt).clone()
                                                && inner == fty
                                            {
                                                return self.sema.types.intern_ref(mutable, ty);
                                            }
                                        }
                                    }
                                    ty
                                })
                            }
                            PatKind::Struct { path: ipath, .. } => self
                                .sema
                                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety)
                                .or_else(|| {
                                    self.sema
                                        .resolve_type_path(ipath, self.mod_id, self.self_ty)
                                }),
                            PatKind::Path(ipath) => self
                                .sema
                                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety),
                            _ => None,
                        };
                        let inner_ty = inner_ty.map(|it| {
                            if let Some(arr_len) = self.hint_option_array_len
                                && let TypeKind::Slice(elem) = self.sema.types.get(it).clone()
                                && !self.sema.types.is_unsized(elem)
                            {
                                self.sema.types.intern_array(elem, arr_len)
                            } else {
                                it
                            }
                        });
                        if let Some(inner_ty) = inner_ty
                            && !self.sema.types.is_unsized(inner_ty)
                        {
                            if path.last().map(String::as_str) == Some("Some")
                                && let Some(ogid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(ot);
                            }
                            if path.last().map(String::as_str) == Some("Ok")
                                && let Some(rgid) = self.sema.core_result_gid()
                            {
                                let err_ty =
                                    self.try_err_hint
                                        .or(self.provisional_result_err)
                                        .unwrap_or_else(|| {
                                            if let TypeKind::Enum(ret_et) =
                                                self.sema.types.get(self.ret_ty).clone()
                                                && let Some(ev) = ret_et.variants.iter().find(|v| {
                                                    v.name == "Err" && v.fields.len() == 1
                                                })
                                            {
                                                ev.fields[0].ty
                                            } else {
                                                TY_UNIT
                                            }
                                        });
                                if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                                    scrutinee.span,
                                ) {
                                    return Some(rt);
                                }
                            }
                            if path.last().map(String::as_str) == Some("Err")
                                && let Some(rgid) = self.sema.core_result_gid()
                                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(TY_UNIT), MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(rt);
                            }
                        }
                    }
                    match &pat.kind {
                        PatKind::TupleStruct { path, elems, .. } if path.len() >= 2 => {
                            if let Some(ty) = self.sema.resolve_type_path(
                                &path[..path.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            ) {
                                let v_fields: Option<Vec<TypeId>> =
                                    match self.sema.types.get(ty).clone() {
                                        TypeKind::Enum(et) => et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == *path.last().unwrap())
                                            .map(|v| v.fields.iter().map(|f| f.ty).collect()),
                                        _ => None,
                                    };
                                if let Some(vfs) = v_fields {
                                    for (ep, &fty) in elems.iter().zip(vfs.iter()) {
                                        if let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &ep.kind
                                            && !matches!(
                                                self.sema.types.get(fty),
                                                TypeKind::Ref { .. }
                                            )
                                            && let Some(bt) = self.scan_stmts_for_var_hint(
                                                bname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                None,
                                            )
                                            && let TypeKind::Ref { mutable, inner } =
                                                self.sema.types.get(bt).clone()
                                            && inner == fty
                                        {
                                            return Some(self.sema.types.intern_ref(mutable, ty));
                                        }
                                    }
                                }
                                return Some(ty);
                            }
                        }
                        PatKind::Path(path) if path.len() >= 2 => {
                            if let Some(ty) = self.sema.resolve_type_path(
                                &path[..path.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            ) {
                                return Some(ty);
                            }
                        }
                        PatKind::Struct { path, .. } => {
                            if let Some(ty) =
                                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                            {
                                return Some(ty);
                            }
                            if path.len() >= 2
                                && let Some(ty) = self.sema.resolve_type_path(
                                    &path[..path.len() - 1],
                                    self.mod_id,
                                    self.self_ty,
                                )
                            {
                                return Some(ty);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                let res = if pat_binds_name(pat, name) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                        self.push_pat_hint_bindings(pat, sty, name);
                    }
                    let r = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    );
                    self.hint_env.truncate(mark);
                    r
                };
                let res = res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_var_hint(name, e))
                });
                if let Some(rt) = res
                    && !self.sema.types.is_unsized(rt)
                {
                    return Some(rt);
                }
                if let Some(ee) = else_expr.as_deref()
                    && let Some(sib) = self.scan_if_sibling_branch_hint(name, then_blk, ee)
                {
                    return Some(sib);
                }
                res
            }
            ExprKind::While { cond, body, .. } => {
                if let Some(t) = self.scan_expr_for_var_hint(name, cond) {
                    return Some(t);
                }
                if cond_let_binds_name(cond, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, name);
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                if let ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = &scrutinee.kind
                    && is_var_path(receiver, name)
                    && matches!(method.as_str(), "pop" | "pop_front" | "pop_back")
                    && ty_args.is_empty()
                    && args.is_empty()
                    && let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let Some(elem_ty) = {
                        let saved_tgid_wl = self.hint_target_gid.take();
                        let res_wl = match &elems[0].kind {
                            PatKind::Tuple {
                                elems: ps,
                                rest_pos: None,
                            } if !ps.is_empty() => {
                                let mut ts = Vec::with_capacity(ps.len());
                                let mut all_ok = true;
                                for (pi, p) in ps.iter().enumerate() {
                                    if let Some(ht) = self
                                        .infer_pat_hint_from_block(
                                            p,
                                            &body.stmts,
                                            body.tail.as_deref(),
                                        )
                                        .or_else(|| {
                                            self.hint_partial_tuple_slots.get(pi).copied().flatten()
                                        })
                                    {
                                        ts.push(ht);
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                }
                                all_ok.then(|| self.sema.types.intern_tuple(ts))
                            }
                            _ => self.infer_pat_hint_from_block(
                                &elems[0],
                                &body.stmts,
                                body.tail.as_deref(),
                            ),
                        };
                        self.hint_target_gid = saved_tgid_wl;
                        res_wl
                    }
                    && !self.sema.types.is_unsized(elem_ty)
                    && let Some(cgid) = self.hint_target_gid.or_else(|| self.sema.core_vec_gid())
                    && self.sema.generic_types[cgid.0 as usize].generics.len() == 1
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(elem_ty)],
                        scrutinee.span,
                    )
                {
                    return Some(cty);
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                } else {
                    self.push_pat_shadow_none(pat, name);
                }
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                if let ExprKind::Range { start, end, .. } = &iter.kind
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                    && bname != name
                {
                    fn expr_uses_var_arith(e: &Expr, name: &str) -> bool {
                        if is_var_path(e, name) {
                            return true;
                        }
                        match &e.kind {
                            ExprKind::Unary {
                                op: UnaryOp::Deref | UnaryOp::Neg | UnaryOp::Not,
                                expr: inner,
                            } => expr_uses_var_arith(inner, name),
                            ExprKind::Binary { lhs, rhs, .. } => {
                                expr_uses_var_arith(lhs, name) || expr_uses_var_arith(rhs, name)
                            }
                            _ => false,
                        }
                    }
                    let endpoint_uses_var = |opt_e: &Option<alloc::boxed::Box<Expr>>| -> bool {
                        opt_e
                            .as_deref()
                            .is_some_and(|e| expr_uses_var_arith(e, name))
                    };
                    if (endpoint_uses_var(start) || endpoint_uses_var(end))
                        && let Some(elem_ty) = self.scan_stmts_for_var_hint(
                            bname,
                            &body.stmts,
                            body.tail.as_deref(),
                            None,
                        )
                        && self.sema.types.is_int(elem_ty)
                        && let Some(t) = start
                            .as_deref()
                            .and_then(|s| self.unwrap_var_use(s, name, elem_ty))
                            .or_else(|| {
                                end.as_deref()
                                    .and_then(|e| self.unwrap_var_use(e, name, elem_ty))
                            })
                    {
                        return Some(t);
                    }
                }
                // Peel `.enumerate()` and `.zip(...)` iterator adaptors while unwrapping the
                // matching tuple slots of `pat` so `for (i, (elem, _)) in v.iter_mut().zip(o).enumerate()`
                // resolves `v` from `elem`'s uses in `body`.
                let mut eff_iter = iter.as_ref();
                let mut eff_pat = pat;
                for _ in 0..4 {
                    match &eff_iter.kind {
                        ExprKind::MethodCall {
                            receiver: r,
                            method: m,
                            args: ma,
                            ..
                        } if m == "enumerate" && ma.is_empty() => {
                            if let PatKind::Tuple { elems, .. } = &eff_pat.kind
                                && elems.len() == 2
                            {
                                eff_iter = r.as_ref();
                                eff_pat = &elems[1];
                                continue;
                            }
                        }
                        ExprKind::MethodCall {
                            receiver: r,
                            method: m,
                            args: ma,
                            ..
                        } if m == "zip" && ma.len() == 1 => {
                            if let PatKind::Tuple { elems, .. } = &eff_pat.kind
                                && elems.len() == 2
                            {
                                if expr_mentions_ident(r, name) {
                                    eff_iter = r.as_ref();
                                    eff_pat = &elems[0];
                                    continue;
                                } else if expr_mentions_ident(&ma[0], name) {
                                    eff_iter = &ma[0];
                                    eff_pat = &elems[1];
                                    continue;
                                }
                            }
                        }
                        _ => {}
                    }
                    break;
                }
                // Handle `for (word, (value, allowed)) in [(lo, lo_mask), (hi, hi_mask), ...].into_iter().enumerate()`
                // where `name` appears in a tuple element of an array literal iterated by the `for` loop.
                let arr_iter_base = match &eff_iter.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } if args.is_empty()
                        && matches!(method.as_str(), "into_iter" | "iter" | "iter_mut") =>
                    {
                        receiver.as_ref()
                    }
                    _ => eff_iter,
                };
                if let ExprKind::Array(arr_elems) = &arr_iter_base.kind
                    && let PatKind::Tuple {
                        elems: pat_elems, ..
                    } = &eff_pat.kind
                    && !pat_elems.is_empty()
                {
                    for ael in arr_elems {
                        if let ExprKind::Tuple(tup_es) = &ael.kind
                            && tup_es.len() == pat_elems.len()
                            && let Some(slot_k) = tup_es.iter().position(|e| is_var_path(e, name))
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat_elems[slot_k].kind
                            && bname != name
                        {
                            let mark = self.hint_env.len();
                            for (j, (ej, pj)) in tup_es.iter().zip(pat_elems.iter()).enumerate() {
                                if j != slot_k
                                    && let Some(jt) = self.quick_infer_expr_ty(ej)
                                {
                                    self.push_pat_hint_bindings(pj, jt, bname);
                                }
                            }
                            let res = self.scan_stmts_for_var_hint(
                                bname,
                                &body.stmts,
                                body.tail.as_deref(),
                                None,
                            );
                            self.hint_env.truncate(mark);
                            if let Some(t) = res {
                                return Some(t);
                            }
                        }
                    }
                }
                let iter_is_var = is_var_path(eff_iter, name);
                let iter_is_method = !iter_is_var
                    && matches!(
                        &eff_iter.kind,
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } if args.is_empty()
                            && matches!(method.as_str(), "iter" | "iter_mut" | "into_iter")
                            && is_var_path(receiver, name)
                    );
                let iter_is_same_type_chunks = !iter_is_var
                    && !iter_is_method
                    && matches!(
                        &eff_iter.kind,
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } if args.is_empty()
                            && matches!(method.as_str(), "chunks" | "chunks_mut")
                            && is_var_path(receiver, name)
                    );
                let iter_is_ref_var = !iter_is_var
                    && !iter_is_method
                    && !iter_is_same_type_chunks
                    && matches!(
                        &eff_iter.kind,
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } if is_var_path(expr, name)
                    );
                if iter_is_var
                    && let PatKind::Slice {
                        prefix,
                        rest: None,
                        suffix,
                    } = &eff_pat.kind
                    && !prefix.is_empty()
                    && suffix.is_empty()
                {
                    let mut elem_ty_opt: Option<TypeId> = None;
                    let mut elem_is_mut_ref = false;
                    for p in prefix {
                        if let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &p.kind
                            && let Some(raw_ty) = {
                                let prev_tgid = self.hint_target_gid.take();
                                let prev_ps =
                                    core::mem::replace(&mut self.hint_prefer_slice, false);
                                let res = self.scan_stmts_for_var_hint(
                                    bname,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                    None,
                                );
                                self.hint_target_gid = prev_tgid;
                                self.hint_prefer_slice = prev_ps;
                                res
                            }
                        {
                            let (et, is_mr) = match *self.sema.types.get(raw_ty) {
                                TypeKind::Ref { mutable, inner } => (inner, mutable),
                                _ => (raw_ty, false),
                            };
                            if !self.sema.types.is_unsized(et) {
                                elem_ty_opt = Some(et);
                                elem_is_mut_ref = is_mr;
                                break;
                            }
                        }
                    }
                    if let Some(et) = elem_ty_opt {
                        let arr_ty = self.sema.types.intern_array(et, prefix.len() as u64);
                        let sl_ty = self.sema.types.intern_slice(arr_ty);
                        return Some(self.sema.types.intern_ref(elem_is_mut_ref, sl_ty));
                    }
                }
                if iter_is_var || iter_is_method || iter_is_same_type_chunks || iter_is_ref_var {
                    let (bname_opt, pat_strips_ref) = match &eff_pat.kind {
                        PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } => (Some(bname.as_str()), false),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } => (Some(bname.as_str()), true),
                            _ => (None, false),
                        },
                        _ => (None, false),
                    };
                    if let Some(bname) = bname_opt
                        && let Some(raw_ty) = {
                            let prev_tgid = self.hint_target_gid.take();
                            let prev_ps = core::mem::replace(&mut self.hint_prefer_slice, false);
                            let res = self.scan_stmts_for_var_hint(
                                bname,
                                &body.stmts,
                                body.tail.as_deref(),
                                None,
                            );
                            self.hint_target_gid = prev_tgid;
                            self.hint_prefer_slice = prev_ps;
                            res
                        }
                    {
                        if iter_is_same_type_chunks {
                            return Some(raw_ty);
                        }
                        let elem_ty = if (iter_is_method || iter_is_ref_var) && !pat_strips_ref {
                            self.sema.types.deref_inner(raw_ty).unwrap_or(raw_ty)
                        } else {
                            raw_ty
                        };
                        if iter_is_var && pat_strips_ref {
                            let slice_ty = self.sema.types.intern_slice(elem_ty);
                            return Some(self.sema.types.intern_ref(false, slice_ty));
                        }
                        if !self.sema.types.is_unsized(elem_ty)
                            && self
                                .hint_target_gid
                                .is_some_and(|g| Some(g) == self.sema.core_vec_gid())
                            && let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem_ty)],
                                iter.span,
                            )
                        {
                            return Some(vt);
                        }
                        if iter_is_var
                            && !self.sema.types.is_unsized(elem_ty)
                            && let Some(rgid) = self.hint_target_gid
                            && matches!(
                                self.sema.generic_types[rgid.0 as usize].name.as_str(),
                                "Range" | "RangeInclusive" | "RangeFrom"
                            )
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(elem_ty)],
                                iter.span,
                            )
                        {
                            return Some(rt);
                        }
                        if !self.sema.types.is_unsized(elem_ty)
                            && self.hint_target_gid.is_none()
                            && self.hint_prefer_slice
                        {
                            if iter_is_var
                                && let TypeKind::Ref { mutable, inner } =
                                    *self.sema.types.get(elem_ty)
                                && !self.sema.types.is_unsized(inner)
                            {
                                let sl = self.sema.types.intern_slice(inner);
                                return Some(self.sema.types.intern_ref(mutable, sl));
                            }
                            return Some(self.sema.types.intern_slice(elem_ty));
                        }
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, iter) {
                    return Some(t);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(et) = self.infer_for_iter_elem_ty(iter, false) {
                    self.push_pat_hint_bindings(pat, et, name);
                } else {
                    self.push_pat_shadow_none(pat, name);
                }
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                fn infer_pat_lit_ty(
                    sema: &mut crate::rust::sema::Sema,
                    mod_id: usize,
                    self_ty: Option<TypeId>,
                    pat: &Pat,
                ) -> Option<TypeId> {
                    match &pat.kind {
                        PatKind::Path(p) => sema
                            .resolve_enum_variant_path(p, mod_id, self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| sema.resolve_type_path(p, mod_id, self_ty)),
                        PatKind::TupleStruct { path: p, elems, .. } => {
                            if p.last().map(String::as_str) == Some("Some")
                                && elems.len() == 1
                                && let Some(inner_ty) =
                                    infer_pat_lit_ty(sema, mod_id, self_ty, &elems[0])
                                && let Some(opt_gid) = sema.core_option_gid()
                                && let Ok(ot) = sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_ty)],
                                    pat.span,
                                )
                            {
                                Some(ot)
                            } else {
                                sema.resolve_enum_variant_path(p, mod_id, self_ty)
                                    .map(|(et, _)| et)
                                    .or_else(|| sema.resolve_type_path(p, mod_id, self_ty))
                            }
                        }
                        PatKind::Struct { path: p, .. } => sema
                            .resolve_enum_variant_path(p, mod_id, self_ty)
                            .map(|(et, _)| et)
                            .or_else(|| sema.resolve_type_path(p, mod_id, self_ty)),
                        PatKind::Lit(lp) => match lp {
                            LitPat::Byte(_) => Some(TY_U8),
                            LitPat::Char(_) => Some(TY_CHAR),
                            LitPat::Str(_) => Some(TY_STR_REF),
                            LitPat::Bool(_) => Some(TY_BOOL),
                            LitPat::Int {
                                suffix: Some(suf), ..
                            } => Some(sema.int_suffix_to_type(*suf)),
                            _ => None,
                        },
                        PatKind::Range { lo, hi, .. } => {
                            let from_e = |e: &Expr| match &e.kind {
                                ExprKind::ByteLit(_) => Some(TY_U8),
                                ExprKind::CharLit(_) => Some(TY_CHAR),
                                ExprKind::IntLit {
                                    suffix: Some(suf), ..
                                } => Some(sema.int_suffix_to_type(*suf)),
                                _ => None,
                            };
                            lo.as_deref()
                                .and_then(from_e)
                                .or_else(|| hi.as_deref().and_then(from_e))
                        }
                        PatKind::Or(ps) => ps
                            .iter()
                            .find_map(|p| infer_pat_lit_ty(sema, mod_id, self_ty, p)),
                        PatKind::Ref { inner, mutable } => {
                            let it = infer_pat_lit_ty(sema, mod_id, self_ty, inner)?;
                            Some(sema.types.intern_ref(*mutable, it))
                        }
                        _ => None,
                    }
                }
                if is_var_path(scrutinee, name) {
                    fn expr_derefs_var(e: &Expr, v: &str) -> bool {
                        match &e.kind {
                            ExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: inner,
                            } if is_var_path(inner, v) => true,
                            ExprKind::Unary { expr: inner, .. }
                            | ExprKind::Cast { expr: inner, .. }
                            | ExprKind::Field { base: inner, .. }
                            | ExprKind::Try(inner)
                            | ExprKind::Let {
                                scrutinee: inner, ..
                            } => expr_derefs_var(inner, v),
                            ExprKind::Binary { lhs, rhs, .. }
                            | ExprKind::Assign { lhs, rhs }
                            | ExprKind::CompoundAssign { lhs, rhs, .. }
                            | ExprKind::Index {
                                base: lhs,
                                index: rhs,
                            } => expr_derefs_var(lhs, v) || expr_derefs_var(rhs, v),
                            ExprKind::Call { callee, args } => {
                                expr_derefs_var(callee, v)
                                    || args.iter().any(|a| expr_derefs_var(a, v))
                            }
                            ExprKind::MethodCall { receiver, args, .. } => {
                                expr_derefs_var(receiver, v)
                                    || args.iter().any(|a| expr_derefs_var(a, v))
                            }
                            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                                es.iter().any(|x| expr_derefs_var(x, v))
                            }
                            ExprKind::StructLit { fields, base, .. } => {
                                fields.iter().any(|(_, fv)| expr_derefs_var(fv, v))
                                    || base.as_deref().is_some_and(|b| expr_derefs_var(b, v))
                            }
                            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                                block.stmts.iter().any(|s| match &s.kind {
                                    StmtKind::Let { init: Some(ie), .. } => expr_derefs_var(ie, v),
                                    StmtKind::Expr { expr, .. } => expr_derefs_var(expr, v),
                                    _ => false,
                                }) || block.tail.as_deref().is_some_and(|t| expr_derefs_var(t, v))
                            }
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                            } => {
                                expr_derefs_var(cond, v)
                                    || then_blk.stmts.iter().any(|s| match &s.kind {
                                        StmtKind::Let { init: Some(ie), .. } => {
                                            expr_derefs_var(ie, v)
                                        }
                                        StmtKind::Expr { expr, .. } => expr_derefs_var(expr, v),
                                        _ => false,
                                    })
                                    || then_blk
                                        .tail
                                        .as_deref()
                                        .is_some_and(|t| expr_derefs_var(t, v))
                                    || else_expr
                                        .as_deref()
                                        .is_some_and(|ee| expr_derefs_var(ee, v))
                            }
                            ExprKind::Match { scrutinee, arms } => {
                                expr_derefs_var(scrutinee, v)
                                    || arms.iter().any(|a| expr_derefs_var(&a.body, v))
                            }
                            _ => false,
                        }
                    }
                    for arm in arms {
                        if let Some(ty) =
                            infer_pat_lit_ty(self.sema, self.mod_id, self.self_ty, &arm.pat)
                        {
                            if let TypeKind::Enum(et) = self.sema.types.get(ty).clone() {
                                let matched_by_ref = arms.iter().any(|a| match &a.pat.kind {
                                    PatKind::Struct { path, fields, .. } => {
                                        let Some(vname) = path.last() else {
                                            return false;
                                        };
                                        let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                                        else {
                                            return false;
                                        };
                                        fields.iter().any(|fp| {
                                            let Some(vf) =
                                                v.fields.iter().find(|f| f.name == fp.name)
                                            else {
                                                return false;
                                            };
                                            !matches!(
                                                self.sema.types.get(vf.ty),
                                                TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                                            ) && matches!(
                                                &fp.pat.kind,
                                                PatKind::Ident {
                                                    name: bn,
                                                    by_ref: false,
                                                    subpat: None,
                                                    ..
                                                } if expr_derefs_var(&a.body, bn)
                                            )
                                        })
                                    }
                                    PatKind::TupleStruct { path, elems, .. } => {
                                        let Some(vname) = path.last() else {
                                            return false;
                                        };
                                        let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                                        else {
                                            return false;
                                        };
                                        elems.iter().zip(v.fields.iter()).any(|(ep, vf)| {
                                            !matches!(
                                                self.sema.types.get(vf.ty),
                                                TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                                            ) && matches!(
                                                &ep.kind,
                                                PatKind::Ident {
                                                    name: bn,
                                                    by_ref: false,
                                                    subpat: None,
                                                    ..
                                                } if expr_derefs_var(&a.body, bn)
                                            )
                                        })
                                    }
                                    _ => false,
                                });
                                if matched_by_ref {
                                    return Some(self.sema.types.intern_ref(false, ty));
                                }
                            }
                            return Some(ty);
                        }
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && path.last().map(String::as_str) == Some("Some")
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            && let Some(inner_ty) = self.scan_expr_for_var_hint(bname, &arm.body)
                            && !self.sema.types.is_unsized(inner_ty)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(inner_ty)],
                                scrutinee.span,
                            )
                        {
                            return Some(ot);
                        }
                    }
                    // Infer `Result<T, E>` (including `Result<T, Option<E>>`) from
                    // `match var { Ok(x) => Ok(x), Err(Some(e)) => Err(e), Err(None) => on_null() }`.
                    if let Some(res_gid) = self.sema.core_result_gid() {
                        let match_out_ty = {
                            let mut out =
                                if matches!(self.sema.types.get(self.ret_ty), TypeKind::Enum(_))
                                    && self
                                        .sema
                                        .mono_type_origin
                                        .get(&self.ret_ty)
                                        .is_some_and(|(g, _)| *g == res_gid)
                                {
                                    Some(self.ret_ty)
                                } else {
                                    None
                                };
                            if out.is_none() {
                                for a in arms {
                                    if let Some(at) = self.quick_infer_expr_ty(&a.body)
                                        && self
                                            .sema
                                            .mono_type_origin
                                            .get(&at)
                                            .is_some_and(|(g, _)| *g == res_gid)
                                    {
                                        out = Some(at);
                                        break;
                                    }
                                }
                            }
                            out
                        };
                        let mut ok_ty: Option<TypeId> = None;
                        let mut err_ty: Option<TypeId> = None;
                        for arm in arms {
                            let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind else {
                                continue;
                            };
                            if elems.len() != 1 {
                                continue;
                            }
                            match path.last().map(String::as_str) {
                                Some("Ok") if ok_ty.is_none() => {
                                    if let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &elems[0].kind
                                    {
                                        ok_ty = match_out_ty
                                            .and_then(|ot| {
                                                self.unwrap_var_use(&arm.body, bname, ot)
                                            })
                                            .or_else(|| {
                                                self.scan_expr_for_var_hint(bname, &arm.body)
                                            });
                                    }
                                }
                                Some("Err") if err_ty.is_none() => {
                                    if let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &elems[0].kind
                                    {
                                        err_ty = match_out_ty
                                            .and_then(|ot| {
                                                self.unwrap_var_use(&arm.body, bname, ot)
                                            })
                                            .or_else(|| {
                                                self.scan_expr_for_var_hint(bname, &arm.body)
                                            });
                                    } else if let PatKind::TupleStruct {
                                        path: ip,
                                        elems: ie,
                                        ..
                                    } = &elems[0].kind
                                        && ip.last().map(String::as_str) == Some("Some")
                                        && ie.len() == 1
                                        && let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &ie[0].kind
                                        && let Some(opt_gid) = self.sema.core_option_gid()
                                        && let Some(inner_e) = match_out_ty
                                            .and_then(|ot| {
                                                self.unwrap_var_use(&arm.body, bname, ot)
                                            })
                                            .or_else(|| {
                                                self.scan_expr_for_var_hint(bname, &arm.body)
                                            })
                                        && let Ok(opt_e) = self.sema.instantiate_generic_type_mono(
                                            opt_gid,
                                            vec![MonoArg::Type(inner_e)],
                                            scrutinee.span,
                                        )
                                    {
                                        err_ty = Some(opt_e);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let (Some(ot), Some(et)) = (ok_ty, err_ty)
                            && !self.sema.types.is_unsized(ot)
                            && !self.sema.types.is_unsized(et)
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                                scrutinee.span,
                            )
                        {
                            return Some(rt);
                        }
                    }
                }
                if let ExprKind::Tuple(selems) = &scrutinee.kind
                    && let Some(slot_idx) = selems.iter().position(|e| is_var_path(e, name))
                {
                    for arm in arms {
                        if let PatKind::Tuple {
                            elems: pelems,
                            rest_pos: None,
                        } = &arm.pat.kind
                            && let Some(slot_pat) = pelems.get(slot_idx)
                        {
                            if let Some(t) =
                                infer_pat_lit_ty(self.sema, self.mod_id, self.self_ty, slot_pat)
                            {
                                return Some(t);
                            }
                            if let PatKind::TupleStruct { path, elems, .. } = &slot_pat.kind
                                && path.last().map(String::as_str) == Some("Some")
                                && elems.len() == 1
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                                && let Some(inner_ty) =
                                    self.scan_expr_for_var_hint(bname, &arm.body)
                                && !self.sema.types.is_unsized(inner_ty)
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(ot);
                            }
                        }
                    }
                }
                if let ExprKind::Field {
                    base,
                    field: FieldName::Named(field),
                } = &scrutinee.kind
                    && is_var_path(base, name)
                    && let Some(tgid) = self.hint_target_gid
                    && let Some(fty) = arms.iter().find_map(|arm| {
                        infer_pat_lit_ty(self.sema, self.mod_id, self.self_ty, &arm.pat)
                    })
                {
                    let tpl = self.sema.generic_types[tgid.0 as usize].clone();
                    if let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind
                        && let StructKind::Named(nfs) = &sd.kind
                        && let Some(fdecl) = nfs.iter().find(|f| f.name == *field)
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &fdecl.ty,
                            fty,
                            &tpl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tpl.mod_id,
                            None,
                        );
                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            expr.span,
                        ) && let Ok(st) = self
                            .sema
                            .instantiate_generic_type_mono(tgid, margs, expr.span)
                        {
                            return Some(st);
                        }
                    }
                }
                if is_var_path(scrutinee, name)
                    && let Some(mty) = arms.iter().find_map(|a| {
                        (!pat_binds_any_var(&a.pat) && !is_untyped_int_expr(&a.body))
                            .then(|| self.quick_infer_expr_ty(&a.body))
                            .flatten()
                    })
                {
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            && let Some(inner_ty) = self.unwrap_var_use(&arm.body, bname, mty)
                        {
                            if path.last().map(String::as_str) == Some("Some")
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(ot);
                            }
                            if path.last().map(String::as_str) == Some("Ok")
                                && let Some(res_gid) = self.sema.core_result_gid()
                                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(inner_ty), MonoArg::Type(TY_UNIT)],
                                    scrutinee.span,
                                )
                            {
                                return Some(rt);
                            }
                        }
                    }
                }
                if is_var_path(scrutinee, name) {
                    let mut match_res_ok: Option<TypeId> = None;
                    let mut match_res_err: Option<TypeId> = None;
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                        {
                            let last = path.last().map(String::as_str);
                            if last == Some("Some")
                                && let Some(inner_ty) =
                                    self.scan_expr_for_var_hint(bname, &arm.body)
                                && !self.sema.types.is_unsized(inner_ty)
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(ot);
                            }
                            if last == Some("Ok") && match_res_ok.is_none() {
                                match_res_ok = if !self.is_inferring_ret
                                    && self.ret_ty != TY_UNIT
                                    && let ExprKind::Call { callee, args } = &arm.body.kind
                                    && args.len() == 1
                                    && is_var_path(&args[0], bname)
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && segs.last().map(String::as_str) == Some("Ok")
                                    && let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty)
                                {
                                    ret_et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                        .map(|v| v.fields[0].ty)
                                } else {
                                    None
                                };
                            }
                            if last == Some("Err") && match_res_err.is_none() {
                                match_res_err = self.scan_expr_for_var_hint(bname, &arm.body);
                            }
                        }
                        if let PatKind::TupleStruct { path, .. }
                        | PatKind::Struct { path, .. }
                        | PatKind::Path(path) = &arm.pat.kind
                            && let Some((enum_ty, _)) =
                                self.sema
                                    .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                        {
                            return Some(enum_ty);
                        }
                        if let PatKind::Path(path) = &arm.pat.kind
                            && let Some((_, cty)) =
                                self.sema
                                    .resolve_const_path(path, self.mod_id, self.self_ty)
                        {
                            return Some(cty);
                        }
                        if let PatKind::Ident {
                            name: cname,
                            subpat: None,
                            ..
                        } = &arm.pat.kind
                            && let Some((_, cty)) = self.sema.resolve_const_path(
                                core::slice::from_ref(cname),
                                self.mod_id,
                                self.self_ty,
                            )
                        {
                            return Some(cty);
                        }
                        if let PatKind::Or(subs) = &arm.pat.kind {
                            for sp in subs {
                                match &sp.kind {
                                    PatKind::Path(path) => {
                                        if let Some((enum_ty, _)) =
                                            self.sema.resolve_enum_variant_path(
                                                path,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            return Some(enum_ty);
                                        }
                                        if let Some((_, cty)) = self.sema.resolve_const_path(
                                            path,
                                            self.mod_id,
                                            self.self_ty,
                                        ) {
                                            return Some(cty);
                                        }
                                    }
                                    PatKind::Ident {
                                        name: cname,
                                        subpat: None,
                                        ..
                                    } => {
                                        if let Some((_, cty)) = self.sema.resolve_const_path(
                                            core::slice::from_ref(cname),
                                            self.mod_id,
                                            self.self_ty,
                                        ) {
                                            return Some(cty);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    if let (Some(ok_ty), Some(err_ty)) = (match_res_ok, match_res_err)
                        && !self.sema.types.is_unsized(ok_ty)
                        && !self.sema.types.is_unsized(err_ty)
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(rt);
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                let sty = self.quick_infer_expr_ty(scrutinee).or_else(|| {
                    if is_untyped_int_expr(scrutinee) {
                        Some(TY_I32)
                    } else if is_untyped_float_expr(scrutinee) {
                        Some(TY_F64)
                    } else {
                        None
                    }
                });
                for arm in arms {
                    if pat_binds_name(&arm.pat, name) {
                        continue;
                    }
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&arm.pat, st, name);
                    } else {
                        fn push_nested_concrete_pat_hints(
                            this: &mut BodyChecker<'_>,
                            pat: &Pat,
                            is_scrut_ref: Option<bool>,
                            skip: &str,
                        ) {
                            match &pat.kind {
                                PatKind::TupleStruct { path, elems, .. } => {
                                    if let Some((enum_ty, _)) = this.sema.resolve_enum_variant_path(
                                        path,
                                        this.mod_id,
                                        this.self_ty,
                                    ) {
                                        let pat_ty = match is_scrut_ref {
                                            Some(m) => this.sema.types.intern_ref(m, enum_ty),
                                            None => enum_ty,
                                        };
                                        this.push_pat_hint_bindings(pat, pat_ty, skip);
                                        return;
                                    }
                                    for el in elems {
                                        push_nested_concrete_pat_hints(this, el, None, skip);
                                    }
                                }
                                PatKind::Struct { path, fields, .. } => {
                                    if let Some((enum_ty, _)) = this.sema.resolve_enum_variant_path(
                                        path,
                                        this.mod_id,
                                        this.self_ty,
                                    ) {
                                        let pat_ty = match is_scrut_ref {
                                            Some(m) => this.sema.types.intern_ref(m, enum_ty),
                                            None => enum_ty,
                                        };
                                        this.push_pat_hint_bindings(pat, pat_ty, skip);
                                        return;
                                    }
                                    for f in fields {
                                        push_nested_concrete_pat_hints(this, &f.pat, None, skip);
                                    }
                                }
                                PatKind::Tuple { elems, .. } => {
                                    for el in elems {
                                        push_nested_concrete_pat_hints(this, el, None, skip);
                                    }
                                }
                                PatKind::Ref { inner, .. } => {
                                    push_nested_concrete_pat_hints(this, inner, None, skip);
                                }
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        push_nested_concrete_pat_hints(
                                            this,
                                            first,
                                            is_scrut_ref,
                                            skip,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        let scrut_ref = match &scrutinee.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                ..
                            } => Some(false),
                            ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                ..
                            } => Some(true),
                            _ => None,
                        };
                        push_nested_concrete_pat_hints(self, &arm.pat, scrut_ref, name);
                    }
                    let mut res = None;
                    if let Some(g) = &arm.guard {
                        res = self.scan_expr_for_var_hint(name, g);
                    }
                    if res.is_none() {
                        if let Some(g) = &arm.guard {
                            self.push_cond_let_bindings(g, name);
                        }
                        res = self.scan_expr_for_var_hint(name, &arm.body);
                    }
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                // Sibling-arm propagation: e.g. `match (a, b) { (true, false) => (nan, y), _ => (x, y) }`.
                let peer_ty = arms
                    .iter()
                    .find_map(|a| {
                        if pat_binds_name(&a.pat, name) || expr_mentions_ident(&a.body, name) {
                            return None;
                        }
                        let mark = self.hint_env.len();
                        if let Some(st) = sty {
                            self.push_pat_hint_bindings(&a.pat, st, name);
                        }
                        let t = self.quick_infer_expr_ty(&a.body);
                        self.hint_env.truncate(mark);
                        t
                    })
                    .or_else(|| {
                        let res_gid = self.sema.core_result_gid()?;
                        let mut ok_ty: Option<TypeId> = None;
                        let mut err_ty: Option<TypeId> = None;
                        for a in arms {
                            if pat_binds_name(&a.pat, name) || expr_mentions_ident(&a.body, name) {
                                continue;
                            }
                            let mut tail = &a.body;
                            while let ExprKind::Block { block, .. } = &tail.kind {
                                if let Some(bt) = block.tail.as_deref() {
                                    tail = bt;
                                } else {
                                    break;
                                }
                            }
                            let ExprKind::Call { callee, args: ca } = &tail.kind else {
                                continue;
                            };
                            if ca.len() != 1 {
                                continue;
                            }
                            let ExprKind::Path { segs, .. } = &callee.kind else {
                                continue;
                            };
                            let last = segs.last().map(String::as_str);
                            if !matches!(last, Some("Ok" | "Err")) {
                                continue;
                            }
                            let mark = self.hint_env.len();
                            if let Some(st) = sty {
                                self.push_pat_hint_bindings(&a.pat, st, name);
                            }
                            let it = self.quick_infer_expr_ty(&ca[0]);
                            self.hint_env.truncate(mark);
                            if let Some(t) = it {
                                if last == Some("Ok") && ok_ty.is_none() {
                                    ok_ty = Some(t);
                                } else if last == Some("Err") && err_ty.is_none() {
                                    err_ty = Some(t);
                                }
                            }
                        }
                        if let (Some(ot), Some(et)) = (ok_ty, err_ty) {
                            self.sema
                                .instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(ot), MonoArg::Type(et)],
                                    expr.span,
                                )
                                .ok()
                        } else {
                            None
                        }
                    });
                if let Some(pty) = peer_ty {
                    for arm in arms {
                        if pat_binds_name(&arm.pat, name) {
                            continue;
                        }
                        if let Some(t) = self.unwrap_var_use(&arm.body, name, pty) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Call { callee, args } => self.scan_call_var_hint(name, callee, args),
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } => self.scan_method_call_var_hint(name, expr, receiver, method, ty_args, args),
            ExprKind::Tuple(es) => {
                for e in es {
                    if let Some(t) = self.scan_expr_for_var_hint(name, e) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Array(es) => {
                for e in es {
                    if let Some(t) = self.scan_expr_for_var_hint(name, e) {
                        return Some(t);
                    }
                }
                let peer_ty = es.iter().find_map(|e| {
                    if expr_mentions_ident(e, name) {
                        return None;
                    }
                    self.quick_infer_expr_ty(e).filter(|&pty| {
                        let inner = self.sema.types.deref_inner(pty).unwrap_or(pty);
                        inner != TY_UNIT
                            && !matches!(
                                self.sema.types.get(inner),
                                TypeKind::FnPtr(_) | TypeKind::DynTrait(_)
                            )
                    })
                });
                if let Some(pty) = peer_ty {
                    for e in es {
                        if let Some(t) = self.unwrap_var_use(e, name, pty) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::FormatPrint { args, .. } | ExprKind::Panic { args, .. } => {
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::FormatWrite { target, args, .. } => {
                if let Some(t) = self.scan_expr_for_var_hint(name, target) {
                    return Some(t);
                }
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Let { scrutinee, .. } => self.scan_expr_for_var_hint(name, scrutinee),
            ExprKind::InlineAsm { operands, .. } => {
                for op in operands {
                    match &op.kind {
                        AsmOperandKind::InOut {
                            in_expr,
                            out_expr,
                            is_split: true,
                            ..
                        } => {
                            if let Some(oe) = out_expr
                                && is_var_path(oe, name)
                                && let Some(t) = self.quick_infer_expr_ty(in_expr)
                            {
                                return Some(t);
                            }
                            if let Some(t) = self.scan_expr_for_var_hint(name, in_expr) {
                                return Some(t);
                            }
                        }
                        AsmOperandKind::In { expr, .. }
                        | AsmOperandKind::InOut {
                            in_expr: expr,
                            is_split: false,
                            ..
                        } => {
                            if let Some(t) = self.scan_expr_for_var_hint(name, expr) {
                                return Some(t);
                            }
                        }
                        _ => {}
                    }
                }
                None
            }
            ExprKind::Break { value: Some(v), .. } => self.scan_expr_for_var_hint(name, v),
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|p| pat_binds_name(&p.pat, name)) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    for cp in params {
                        if let Some(te) = &cp.ty
                            && !type_expr_has_infer(te)
                            && let Ok(pty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        {
                            self.push_pat_hint_bindings(&cp.pat, pty, name);
                        }
                    }
                    let saved_inf_ret = self.is_inferring_ret;
                    self.is_inferring_ret = true;
                    let res = self.scan_expr_for_var_hint(name, body);
                    self.is_inferring_ret = saved_inf_ret;
                    self.hint_env.truncate(mark);
                    res
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let (Some(s), Some(e)) = (start, end) {
                    if let Some(et) = self.quick_infer_expr_ty(e)
                        && let Some(t) = self.unwrap_var_use(s, name, et)
                    {
                        return Some(t);
                    }
                    if let Some(st) = self.quick_infer_expr_ty(s)
                        && let Some(t) = self.unwrap_var_use(e, name, st)
                    {
                        return Some(t);
                    }
                }
                start
                    .as_deref()
                    .and_then(|s| self.scan_expr_for_var_hint(name, s))
                    .or_else(|| {
                        end.as_deref()
                            .and_then(|e| self.scan_expr_for_var_hint(name, e))
                    })
            }
            ExprKind::Index { base, index } => {
                if let ExprKind::Range { start, end, .. } = &index.kind {
                    if let Some(s) = start
                        && let Some(t) = self.unwrap_var_use(s, name, TY_USIZE)
                    {
                        return Some(t);
                    }
                    if let Some(e) = end
                        && let Some(t) = self.unwrap_var_use(e, name, TY_USIZE)
                    {
                        return Some(t);
                    }
                }
                let base_uses_usize_index = match self.quick_infer_expr_ty(base) {
                    None => true,
                    Some(bty) => {
                        let mut cur = bty;
                        for _ in 0..4 {
                            if let Some(inner) = self.sema.types.deref_inner(cur) {
                                cur = inner;
                            } else if let Some(bi) = self.sema.box_inner_ty(cur) {
                                cur = bi;
                            } else {
                                break;
                            }
                        }
                        if matches!(
                            self.sema.types.get(cur),
                            TypeKind::Slice(_) | TypeKind::Array { .. } | TypeKind::Str
                        ) || self.sema.vec_elem_ty(cur).is_some()
                            || self.sema.is_string_ty(cur)
                        {
                            true
                        } else if let Some((bgid, bmargs)) =
                            self.sema.mono_type_origin.get(&cur).cloned()
                            && matches!(
                                self.sema.generic_types[bgid.0 as usize].name.as_str(),
                                "IndexSlice" | "IndexVec"
                            )
                            && let Some(&MonoArg::Type(idx_ty)) = bmargs.first()
                        {
                            if let Some(t) = self.unwrap_var_use(index, name, idx_ty) {
                                return Some(t);
                            }
                            false
                        } else if let Some(idx_tid) = self.sema.core_trait_id("ops", "Index") {
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    cur,
                                    "index",
                                    Some(idx_tid),
                                    &[TY_USIZE],
                                )
                                .is_some()
                        } else {
                            false
                        }
                    }
                };
                if base_uses_usize_index && let Some(t) = self.unwrap_var_use(index, name, TY_USIZE)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, base)
                    .or_else(|| self.scan_expr_for_var_hint(name, index))
            }
            ExprKind::Async { body, .. } => {
                self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None)
            }
            _ => None,
        }
    }

    #[inline(never)]
    fn scan_call_var_hint(&mut self, name: &str, callee: &Expr, args: &[Expr]) -> Option<TypeId> {
        if !matches!(
            callee.kind,
            ExprKind::Path { .. } | ExprKind::QualifiedPath { .. }
        ) && let Some(cty) = self.quick_infer_expr_ty(callee)
        {
            let cinner = self.sema.types.deref_inner(cty).unwrap_or(cty);
            if let TypeKind::FnPtr(fp) = self.sema.types.get(cinner).clone() {
                for (a, &pt) in args.iter().zip(fp.params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt) {
                        return Some(t);
                    }
                }
            }
        }
        if let ExprKind::QualifiedPath {
            self_ty: ty,
            trait_path,
            item,
            ..
        } = &callee.kind
            && !args.is_empty()
            && !type_expr_has_infer(ty)
            && let Ok(self_ty) = self.sema.resolve_type(ty, self.mod_id, self.self_ty)
        {
            let req_tid = trait_path
                .as_ref()
                .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                self.sema.find_trait_impl_method(self_ty, item, req_tid)
            {
                for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                    let pt_opt = match fp {
                        FnParam::SelfParam { is_ref, is_mut, .. } => Some(if *is_ref {
                            self.sema.types.intern_ref(*is_mut, self_ty)
                        } else {
                            self_ty
                        }),
                        FnParam::Typed { ty: pte, .. } => self.try_resolve_under(
                            pte,
                            fn_mod,
                            Some(self_ty),
                            Some(&imp_subst),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        ),
                    };
                    if let Some(pt) = pt_opt
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                    {
                        return Some(t);
                    }
                }
            }
        }
        if let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        {
            if segs.len() >= 2
                && !parent_ty_args.is_empty()
                && !parent_ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Ok(owner_ty) = self.sema.instantiate_generic_type(
                    gid,
                    parent_ty_args,
                    self.mod_id,
                    self.self_ty,
                    callee.span,
                )
            {
                let mname = segs.last().unwrap();
                if let Some(fid) = self.sema.get_inherent_method(owner_ty, mname) {
                    let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                    for (a, &pt) in args.iter().zip(params.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            return Some(t);
                        }
                    }
                } else if let Some((imp_idx, mut imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) =
                    self.sema
                        .find_generic_impl_method(owner_ty, mname)
                        .map(|(i, s, f, a, m, fi)| (Some(i), s, f, a, m, fi, false))
                        .or_else(|| {
                            self.sema
                                .find_trait_impl_method(owner_ty, mname, None)
                                .map(|(i, s, f, a, m, fi)| (Some(i), s, f, a, m, fi, true))
                        })
                        .map(|(i, s, f, a, m, fi, is_tr)| ((i, is_tr), s, f, a, m, fi))
                {
                    // Propagate `where` trait bounds from the matched trait impl (e.g.
                    // `impl<T, U, E, F, R> FieldDecode<(T, U), R> for PairEncoder<E, F> where E: FieldDecode<T, R>, F: FieldDecode<U, R>`)
                    // using the caller's known `ty_trait_bound_hints`.
                    if let (Some(ti_idx), true) = imp_idx
                        && !imp_subst.trait_header_bound
                    {
                        let (ti_mod, ti_gens, ti_wtb, ti_tgt_args, ti_trait_id, ti_targs, ti_span) = {
                            let ti = &self.sema.trait_impls[ti_idx];
                            let tgt_args = match &ti.block.target.kind {
                                TypeExprKind::Path { args, .. } => args.clone(),
                                _ => Vec::new(),
                            };
                            let targs = ti
                                .block
                                .trait_path
                                .as_ref()
                                .map_or_else(Vec::new, |(_, a)| a.clone());
                            (
                                ti.mod_id,
                                ti.block.generics.clone(),
                                ti.block.where_trait_bounds.clone(),
                                tgt_args,
                                ti.trait_id,
                                targs,
                                ti.block.span,
                            )
                        };
                        let mut param_arg_names: BTreeMap<String, String> = BTreeMap::new();
                        for (tga, pga) in ti_tgt_args.iter().zip(parent_ty_args.iter()) {
                            if let (
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ts, args: ta },
                                    ..
                                }),
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Path { segs: ps, args: pa },
                                    ..
                                }),
                            ) = (tga, pga)
                                && ts.len() == 1
                                && ta.is_empty()
                                && ps.len() == 1
                                && pa.is_empty()
                            {
                                param_arg_names.insert(ts[0].clone(), ps[0].clone());
                            }
                        }
                        let mut all_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> =
                            Vec::new();
                        for gp in &ti_gens {
                            if let GenericParam::Type {
                                name: gname,
                                trait_bound_args,
                                ..
                            } = gp
                            {
                                for (tpath, targs) in trait_bound_args {
                                    if !targs.is_empty() {
                                        all_bounds.push((
                                            TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: vec![gname.clone()],
                                                    args: Vec::new(),
                                                },
                                                span: Span::DUMMY,
                                            },
                                            tpath.clone(),
                                            targs.clone(),
                                        ));
                                    }
                                }
                            }
                        }
                        all_bounds.extend(ti_wtb);
                        if !all_bounds.is_empty() {
                            let mut inf_t = imp_subst.types.clone();
                            let mut inf_c = imp_subst.consts.clone();
                            for (lhs_te, tpath, targs) in &all_bounds {
                                if targs.is_empty() {
                                    continue;
                                }
                                let Some(btid) = self.sema.resolve_trait_path(tpath, ti_mod) else {
                                    continue;
                                };
                                let Some(lhs_ty) = self.try_resolve_under(
                                    lhs_te,
                                    ti_mod,
                                    Some(owner_ty),
                                    None,
                                    &inf_t,
                                    &inf_c,
                                ) else {
                                    continue;
                                };
                                let caller_param_hints = match &lhs_te.kind {
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() =>
                                    {
                                        param_arg_names.get(&segs[0]).and_then(|cp| {
                                            self.sema
                                                .subst_stack
                                                .last()
                                                .and_then(|s| s.trait_bound_args.get(cp))
                                                .cloned()
                                        })
                                    }
                                    _ => None,
                                };
                                let thints_opt = caller_param_hints
                                    .or_else(|| self.ty_trait_bound_hints.get(&lhs_ty).cloned());
                                if let Some(thints) = thints_opt {
                                    for (htid, hargs) in &thints {
                                        if *htid != btid || hargs.len() != targs.len() {
                                            continue;
                                        }
                                        let compat =
                                            targs.iter().zip(hargs.iter()).all(|(ga, &ht)| {
                                                let GenericArg::Type(te) = ga else {
                                                    return true;
                                                };
                                                match self.try_resolve_under(
                                                    te,
                                                    ti_mod,
                                                    Some(owner_ty),
                                                    None,
                                                    &inf_t,
                                                    &inf_c,
                                                ) {
                                                    Some(rt) => rt == ht,
                                                    None => true,
                                                }
                                            });
                                        if compat {
                                            for (ga, &ht) in targs.iter().zip(hargs.iter()) {
                                                if let GenericArg::Type(te) = ga {
                                                    self.sema.unify_type_expr(
                                                        te,
                                                        ht,
                                                        &ti_gens,
                                                        &mut inf_t,
                                                        &mut inf_c,
                                                        ti_mod,
                                                        Some(owner_ty),
                                                    );
                                                }
                                            }
                                            break;
                                        }
                                    }
                                }
                            }
                            imp_subst.types = inf_t;
                            imp_subst.consts = inf_c;
                            let is_default = self.sema.trait_impl_uses_default_method(
                                &self.sema.trait_impls[ti_idx],
                                mname,
                            );
                            if is_default {
                                self.sema.bind_trait_impl_header_type_args_ex(
                                    &ti_gens,
                                    ti_trait_id,
                                    &ti_targs,
                                    ti_mod,
                                    ti_span,
                                    owner_ty,
                                    &mut imp_subst,
                                    true,
                                );
                            }
                        }
                    }
                    let typed_params: Vec<TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { pat, ty, .. }
                                if !matches!(
                                    &pat.kind,
                                    PatKind::Ident { name: pn, .. } if pn == "self"
                                ) =>
                            {
                                Some(ty.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    self.sema.push_subst(imp_subst);
                    let mut found = None;
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !type_expr_has_infer(pte)
                            && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(owner_ty))
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            found = Some(t);
                            break;
                        }
                    }
                    self.sema.pop_subst();
                    if found.is_some() {
                        return found;
                    }
                }
            }
            if segs.len() == 1
                && ty_args.is_empty()
                && let Some(lty) = self
                    .hint_env
                    .get(&segs[0])
                    .flatten()
                    .or_else(|| self.capturable_var_ty(&segs[0]))
            {
                let derefed = self.sema.types.deref_inner(lty).unwrap_or(lty);
                if let Some(cinfo) = self.sema.closures.get(&derefed).cloned() {
                    for (a, &pt) in args.iter().zip(cinfo.params.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt) {
                            return Some(t);
                        }
                    }
                } else if let TypeKind::FnPtr(fp) = self.sema.types.get(derefed).clone() {
                    for (a, &pt) in args.iter().zip(fp.params.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt) {
                            return Some(t);
                        }
                    }
                } else if let TypeKind::DynTrait(dt) = self.sema.types.get(derefed).clone()
                    && let Some((ref dparams, _)) = dt.fn_sig
                {
                    for (a, &pt) in args.iter().zip(dparams.iter()) {
                        if let Some(t) = self.unwrap_var_use(a, name, pt) {
                            return Some(t);
                        }
                    }
                }
            }
            if args.len() == 1
                && segs.last().map(String::as_str) == Some("transmute")
                && ty_args.len() == 2
                && let GenericArg::Type(src_te) = &ty_args[0]
                && !type_expr_has_infer(src_te)
                && let Ok(src_ty) = self.sema.resolve_type(src_te, self.mod_id, self.self_ty)
                && let Some(t) = self.unwrap_var_use(&args[0], name, src_ty)
            {
                return Some(t);
            }
            if args.len() == 2
                && segs.last().map(String::as_str) == Some("swap")
                && segs.len() >= 2
                && segs[segs.len() - 2] == "mem"
            {
                let arg_is_bound_local = |this: &Self, e: &Expr| -> bool {
                    let inner = match &e.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => e,
                    };
                    if let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &inner.kind
                        && segs.len() == 1
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        this.lookup_local(&segs[0]).is_some()
                    } else {
                        false
                    }
                };
                if expr_mentions_ident(&args[0], name)
                    && !expr_mentions_ident(&args[1], name)
                    && arg_is_bound_local(self, &args[1])
                    && let Some(ot) = self.quick_infer_expr_ty_ex(&args[1], false)
                    && let Some(t) = self.unwrap_var_use(&args[0], name, ot)
                {
                    return Some(t);
                }
                if expr_mentions_ident(&args[1], name)
                    && !expr_mentions_ident(&args[0], name)
                    && arg_is_bound_local(self, &args[0])
                    && let Some(ot) = self.quick_infer_expr_ty_ex(&args[0], false)
                    && let Some(t) = self.unwrap_var_use(&args[1], name, ot)
                {
                    return Some(t);
                }
            }
            if segs.len() == 2
                && args.len() == 1
                && matches!(
                    segs[1].as_str(),
                    "from_be_bytes" | "from_le_bytes" | "from_ne_bytes"
                )
            {
                let byte_len: Option<u64> = match segs[0].as_str() {
                    "u8" | "i8" => Some(1),
                    "u16" | "i16" => Some(2),
                    "u32" | "i32" | "f32" => Some(4),
                    "u64" | "i64" | "f64" | "usize" | "isize" => Some(8),
                    "u128" | "i128" => Some(16),
                    _ => None,
                };
                if let Some(n) = byte_len {
                    let arr_ty = self.sema.types.intern_array(TY_U8, n);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, arr_ty) {
                        return Some(t);
                    }
                }
            }
            if segs.len() == 2
                && !args.is_empty()
                && let Some(prim_ty) = crate::rust::sema::resolve::primitive_type(&segs[0])
                && matches!(
                    segs[1].as_str(),
                    "to_le_bytes"
                        | "to_be_bytes"
                        | "to_ne_bytes"
                        | "swap_bytes"
                        | "reverse_bits"
                        | "count_ones"
                        | "count_zeros"
                        | "leading_zeros"
                        | "trailing_zeros"
                        | "leading_ones"
                        | "trailing_ones"
                        | "to_bits"
                        | "to_le"
                        | "to_be"
                        | "from_le"
                        | "from_be"
                        | "abs"
                        | "signum"
                        | "is_power_of_two"
                        | "next_power_of_two"
                        | "wrapping_add"
                        | "wrapping_sub"
                        | "wrapping_mul"
                        | "wrapping_div"
                        | "wrapping_rem"
                        | "wrapping_neg"
                        | "saturating_add"
                        | "saturating_sub"
                        | "saturating_mul"
                        | "checked_add"
                        | "checked_sub"
                        | "checked_mul"
                        | "checked_div"
                        | "checked_rem"
                        | "overflowing_add"
                        | "overflowing_sub"
                        | "overflowing_mul"
                        | "min"
                        | "max"
                        | "clamp"
                )
            {
                if let Some(t) = self.unwrap_var_use(&args[0], name, prim_ty) {
                    return Some(t);
                }
                if args.len() >= 2
                    && matches!(
                        segs[1].as_str(),
                        "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                            | "wrapping_div"
                            | "wrapping_rem"
                            | "saturating_add"
                            | "saturating_sub"
                            | "saturating_mul"
                            | "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "checked_div"
                            | "checked_rem"
                            | "overflowing_add"
                            | "overflowing_sub"
                            | "overflowing_mul"
                            | "min"
                            | "max"
                            | "clamp"
                    )
                {
                    for a in &args[1..] {
                        if let Some(t) = self.unwrap_var_use(a, name, prim_ty) {
                            return Some(t);
                        }
                    }
                }
            }
            let shadowed_by_local = segs.len() == 1
                && (self.hint_env.get(&segs[0]).is_some() || self.lookup_local(&segs[0]).is_some());
            if !shadowed_by_local
                && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        return Some(t);
                    }
                }
            } else if !shadowed_by_local
                && let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id)
            {
                let params = self.sema.extern_fns[eid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        return Some(t);
                    }
                }
            } else if segs.len() >= 2
                && let Some(owner_ty) = self.sema.resolve_type_path_or_assoc(
                    &segs[..segs.len() - 1],
                    self.mod_id,
                    self.self_ty,
                )
                && let Some(fid) = self
                    .sema
                    .get_inherent_method(owner_ty, segs.last().unwrap())
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        return Some(t);
                    }
                }
            } else if segs.len() >= 2
                && let Some(owner_ty) = self.sema.resolve_type_path_or_assoc(
                    &segs[..segs.len() - 1],
                    self.mod_id,
                    self.self_ty,
                )
                && let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) = self
                    .sema
                    .find_generic_impl_method(owner_ty, segs.last().unwrap())
                    .or_else(|| {
                        let mname = segs.last().unwrap();
                        if matches!(mname.as_str(), "from" | "try_from" | "into" | "try_into") {
                            return None;
                        }
                        if let Some(thints) = self.ty_trait_bound_hints.get(&owner_ty).cloned() {
                            for (btid, bargs) in &thints {
                                if !bargs.is_empty()
                                    && let Some(m) =
                                        self.sema.find_trait_impl_method_with_trait_args(
                                            owner_ty,
                                            mname,
                                            Some(*btid),
                                            bargs,
                                        )
                                {
                                    return Some(m);
                                }
                            }
                        }
                        let m = self.sema.find_trait_impl_method(owner_ty, mname, None)?;
                        let imp = &self.sema.trait_impls[m.0];
                        if imp
                            .block
                            .trait_path
                            .as_ref()
                            .is_some_and(|(_, a)| !a.is_empty())
                        {
                            return None;
                        }
                        Some(m)
                    })
            {
                let typed_params: Vec<TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { pat, ty, .. }
                            if !matches!(
                                &pat.kind,
                                PatKind::Ident { name: pn, .. } if pn == "self"
                            ) =>
                        {
                            Some(ty.clone())
                        }
                        _ => None,
                    })
                    .collect();
                self.sema.push_subst(imp_subst);
                let mut found = None;
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    let pt_opt = if !type_expr_has_infer(pte) {
                        self.sema
                            .resolve_type(pte, fn_mod, Some(owner_ty))
                            .ok()
                            .or_else(|| {
                                if fdecl.name == "is_safe"
                                    && !fdecl.generics.is_empty()
                                    && expr_mentions_ident(a, name)
                                {
                                    let mut tmp_subst =
                                        self.sema.subst_stack.last().cloned().unwrap_or_default();
                                    for gp in &fdecl.generics {
                                        if let GenericParam::Type { name: gn, .. } = gp {
                                            tmp_subst.types.entry(gn.clone()).or_insert(TY_UNIT);
                                        }
                                    }
                                    self.sema.push_subst(tmp_subst);
                                    let r =
                                        self.sema.resolve_type(pte, fn_mod, Some(owner_ty)).ok();
                                    self.sema.pop_subst();
                                    r
                                } else {
                                    None
                                }
                            })
                    } else {
                        None
                    };
                    if let Some(pt) = pt_opt
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                        && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                    {
                        found = Some(t);
                        break;
                    }
                    if found.is_none()
                        && (self.hint_target_gid == self.sema.core_vec_gid()
                            || (self.hint_target_gid.is_none() && self.hint_prefer_slice))
                        && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &pte.kind
                    {
                        for (tpath, aname, ate) in assoc_bounds {
                            if matches!(
                                tpath.last().map(String::as_str),
                                Some("IntoIterator" | "Iterator")
                            ) && aname == "Item"
                                && !type_expr_has_infer(ate)
                                && let Ok(item_ty) =
                                    self.sema.resolve_type(ate, fn_mod, Some(owner_ty))
                                && !self.sema.types.is_unsized(item_ty)
                            {
                                let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid() {
                                    self.sema.core_vec_gid().and_then(|vgid| {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                vgid,
                                                vec![MonoArg::Type(item_ty)],
                                                a.span,
                                            )
                                            .ok()
                                    })
                                } else {
                                    Some(self.sema.types.intern_slice(item_ty))
                                };
                                if let Some(sty) = seq_ty
                                    && let Some(t) = self.unwrap_var_use(a, name, sty)
                                {
                                    found = Some(t);
                                    break;
                                }
                            }
                        }
                        if found.is_some() {
                            break;
                        }
                    }
                    if let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && let Some(GenericParam::Type {
                            trait_bound_args,
                            assoc_bounds,
                            ..
                        }) = fdecl.generics.iter().find(|gp| {
                            matches!(gp, GenericParam::Type { name: gn, .. } if gn == &psegs[0])
                        })
                    {
                        for (tpath, targs) in trait_bound_args {
                            let tlast = tpath.last().map(String::as_str);
                            if matches!(tlast, Some("Into"))
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                                && !type_expr_has_infer(target_te)
                                && let Ok(target_ty) =
                                    self.sema.resolve_type(target_te, fn_mod, Some(owner_ty))
                                && !matches!(self.sema.types.get(target_ty), TypeKind::DynTrait(_))
                                && !self.sema.box_inner_ty(target_ty).is_some_and(|bi| {
                                    matches!(self.sema.types.get(bi), TypeKind::DynTrait(_))
                                })
                                && (self.sema.types.is_numeric(target_ty)
                                    || self.hint_target_gid.is_some_and(|g| {
                                        let eff_g = self.unwrap_generic_type_alias(g);
                                        self.sema.mono_type_origin.get(&target_ty).is_some_and(
                                            |(og, _)| self.unwrap_generic_type_alias(*og) == eff_g,
                                        ) && !self.has_cross_inst_from_impl(eff_g, target_ty)
                                    }))
                                && let Some(t) = self.unwrap_var_use(a, name, target_ty)
                            {
                                found = Some(t);
                                break;
                            }
                        }
                        if found.is_none()
                            && (self.hint_target_gid == self.sema.core_vec_gid()
                                || (self.hint_target_gid.is_none() && self.hint_prefer_slice))
                        {
                            for (tpath, aname, ate) in assoc_bounds {
                                if tpath.last().map(String::as_str) == Some("IntoIterator")
                                    && aname == "Item"
                                    && !type_expr_has_infer(ate)
                                    && let Ok(item_ty) =
                                        self.sema.resolve_type(ate, fn_mod, Some(owner_ty))
                                    && !self.sema.types.is_unsized(item_ty)
                                {
                                    let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid()
                                    {
                                        self.sema.core_vec_gid().and_then(|vgid| {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    vgid,
                                                    vec![MonoArg::Type(item_ty)],
                                                    a.span,
                                                )
                                                .ok()
                                        })
                                    } else {
                                        Some(self.sema.types.intern_slice(item_ty))
                                    };
                                    if let Some(sty) = seq_ty
                                        && let Some(t) = self.unwrap_var_use(a, name, sty)
                                    {
                                        found = Some(t);
                                        break;
                                    }
                                }
                            }
                        }
                        if found.is_some() {
                            break;
                        }
                    }
                    let inner_a = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => a,
                    };
                    let inner_pte = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    if let ExprKind::Closure { params, body, .. } = &inner_a.kind {
                        let fn_bound_opt = match &inner_pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fdecl.generics.iter().find_map(|g| match g {
                                    GenericParam::Type {
                                        name: gname,
                                        fn_bound: Some(fb),
                                        ..
                                    } if gname == &psegs[0] => Some(fb),
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(fb) = fn_bound_opt {
                            if let Some(ret_te) = fb.ret.as_ref()
                                && let Ok(rt) =
                                    self.sema.resolve_type(ret_te, fn_mod, Some(owner_ty))
                            {
                                let saved_sub = self.sema.subst_stack.pop();
                                let u = self.unwrap_var_use(body, name, rt);
                                if let Some(s) = saved_sub {
                                    self.sema.subst_stack.push(s);
                                }
                                if let Some(t) = u {
                                    found = Some(t);
                                    break;
                                }
                            }
                            let mark = self.hint_env.len();
                            for (cp, p_te) in params.iter().zip(fb.params.iter()) {
                                if let Ok(pt) = self.sema.resolve_type(p_te, fn_mod, Some(owner_ty))
                                {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let saved_sub = self.sema.subst_stack.pop();
                            let saved_inf_ret = self.is_inferring_ret;
                            self.is_inferring_ret = true;
                            let cf = self.scan_expr_for_var_hint(name, body);
                            self.is_inferring_ret = saved_inf_ret;
                            if let Some(s) = saved_sub {
                                self.sema.subst_stack.push(s);
                            }
                            self.hint_env.truncate(mark);
                            if cf.is_some() {
                                found = cf;
                                break;
                            }
                        }
                    }
                }
                self.sema.pop_subst();
                if found.is_some() {
                    return found;
                }
            } else if segs.len() >= 2
                && !args.is_empty()
                && let Some(tid) = self
                    .sema
                    .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
            {
                let mname = segs.last().unwrap();
                if let Some(arg0_ty) = self.quick_infer_expr_ty(&args[0]) {
                    let mut self_cands = vec![arg0_ty];
                    if let Some(inner) = self.sema.types.deref_inner(arg0_ty) {
                        self_cands.push(inner);
                    }
                    if let Some(inner) = self.sema.box_inner_ty(arg0_ty) {
                        self_cands.push(inner);
                    }
                    for self_cand in self_cands {
                        if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                            .sema
                            .find_trait_impl_method(self_cand, mname, Some(tid))
                        {
                            for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                                let pt_opt = match fp {
                                    FnParam::SelfParam { is_ref, is_mut, .. } => Some(if *is_ref {
                                        self.sema.types.intern_ref(*is_mut, self_cand)
                                    } else {
                                        self_cand
                                    }),
                                    FnParam::Typed { ty: pte, .. } => self.try_resolve_under(
                                        pte,
                                        fn_mod,
                                        Some(self_cand),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ),
                                };
                                if let Some(pt) = pt_opt
                                    && let Some(t) = self.unwrap_var_use(a, name, pt)
                                    && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                                {
                                    return Some(t);
                                }
                            }
                        }
                    }
                }
                // Static trait method with concrete parameter types (e.g. `FromAsm::from_asm(r0)`
                // where `fn from_asm(raw: *mut Opaque) -> Self`).
                let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                let tr_fn = self.sema.traits[tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .find_map(|ti| match ti {
                        TraitItem::Fn(f) if f.name == *mname => Some(f.clone()),
                        _ => None,
                    });
                if let Some(fdecl) = tr_fn {
                    for (a, fp) in args.iter().zip(fdecl.params.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = fp
                            && !type_expr_has_infer(pte)
                            && let Ok(pt) = self.sema.resolve_type(pte, tr_mod, None)
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            return Some(t);
                        }
                    }
                }
            } else if segs.len() >= 2
                && let Some(gid) = self
                    .sema
                    .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                && let Some((_, imp, fdecl, _)) = self.sema.find_generic_impl_for_type_template(
                    self.unwrap_generic_type_alias(gid),
                    segs.last().unwrap(),
                )
            {
                let typed_params: Vec<TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { pat, ty, .. }
                            if !matches!(
                                &pat.kind,
                                PatKind::Ident { name: pn, .. } if pn == "self"
                            ) =>
                        {
                            Some(ty.clone())
                        }
                        _ => None,
                    })
                    .collect();
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                let replaced_params: Vec<TypeExpr> = typed_params
                    .iter()
                    .map(|pte| super::ast_util::replace_self_type_expr(pte, &imp.block.target))
                    .collect();
                for (a, pte) in args.iter().zip(replaced_params.iter()) {
                    if !expr_mentions_ident(a, name)
                        && !matches!(a.kind, ExprKind::Closure { .. })
                        && let Some(aty) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte, aty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                        );
                    }
                }
                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                if !inf_t.is_empty() || !inf_c.is_empty() {
                    self.sema.subst_stack.push(SubstEnv {
                        types: inf_t,
                        consts: inf_c,
                        ..SubstEnv::default()
                    });
                }
                for (a, pte) in args.iter().zip(replaced_params.iter()) {
                    if let Ok(pt) = self.sema.resolve_type(pte, imp.mod_id, None) {
                        let cur_subst =
                            core::mem::replace(&mut self.sema.subst_stack, saved_subst.clone());
                        if let Some(t) = self.unwrap_var_use(a, name, pt)
                            && !matches!(self.sema.types.get(t), TypeKind::DynTrait(_))
                        {
                            return Some(t);
                        }
                        self.sema.subst_stack = cur_subst;
                    }
                }
                self.sema.subst_stack = saved_subst;
                if let Some(hgid) = self.hint_target_gid {
                    let eff_hgid = self.unwrap_generic_type_alias(hgid);
                    for (a, pte) in args.iter().zip(replaced_params.iter()) {
                        let inner_a = match &a.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } => expr.as_ref(),
                            _ => a,
                        };
                        if !is_var_path(inner_a, name) {
                            continue;
                        }
                        let inner_pte = match &pte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => pte,
                        };
                        let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &inner_pte.kind
                        else {
                            continue;
                        };
                        if psegs.len() != 1 || !pargs.is_empty() {
                            continue;
                        }
                        let pname = &psegs[0];
                        let mut bounds: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
                        for gp in &all_gens {
                            if let GenericParam::Type {
                                name: gn,
                                trait_bound_args,
                                ..
                            } = gp
                                && gn == pname
                            {
                                bounds.extend(trait_bound_args.iter().cloned());
                            }
                        }
                        for (lhs_te, tpath, targs) in imp
                            .block
                            .where_trait_bounds
                            .iter()
                            .chain(fdecl.where_trait_bounds.iter())
                        {
                            if let TypeExprKind::Path {
                                segs: ls, args: la, ..
                            } = &lhs_te.kind
                                && ls.len() == 1
                                && la.is_empty()
                                && &ls[0] == pname
                            {
                                bounds.push((tpath.clone(), targs.clone()));
                            }
                        }
                        for (tpath, targs) in bounds {
                            if targs.is_empty() {
                                continue;
                            }
                            let Some(btid) = self.sema.resolve_trait_path(&tpath, imp.mod_id)
                            else {
                                continue;
                            };
                            let mut resolved_targs: Vec<Option<TypeId>> =
                                Vec::with_capacity(targs.len());
                            for ta in &targs {
                                let rt = match ta {
                                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                        self.sema.resolve_type(te, imp.mod_id, None).ok()
                                    }
                                    _ => None,
                                };
                                resolved_targs.push(rt);
                            }
                            if resolved_targs.iter().all(Option::is_none) {
                                continue;
                            }
                            let ti_cands: Vec<(
                                usize,
                                TypeExpr,
                                Vec<GenericParam>,
                                Vec<GenericArg>,
                            )> = self
                                .sema
                                .trait_impls
                                .iter()
                                .filter(|ti| ti.trait_id == Some(btid))
                                .filter_map(|ti| {
                                    let TypeExprKind::Path { segs: tsegs, .. } =
                                        &ti.block.target.kind
                                    else {
                                        return None;
                                    };
                                    let tg =
                                        self.sema.resolve_generic_type_path(tsegs, ti.mod_id)?;
                                    if self.unwrap_generic_type_alias(tg) != eff_hgid {
                                        return None;
                                    }
                                    let (_, ti_targs) = ti.block.trait_path.as_ref()?;
                                    if ti_targs.len() != resolved_targs.len() {
                                        return None;
                                    }
                                    Some((
                                        ti.mod_id,
                                        ti.block.target.clone(),
                                        ti.block.generics.clone(),
                                        ti_targs.clone(),
                                    ))
                                })
                                .collect();
                            for (ti_mod, ti_target, ti_gens, ti_targs) in ti_cands {
                                let mut ti_inf_t = BTreeMap::new();
                                let mut ti_inf_c = BTreeMap::new();
                                for (ta_pat, rt_opt) in ti_targs.iter().zip(resolved_targs.iter()) {
                                    if let (GenericArg::Type(pte_i), Some(rt_i)) = (ta_pat, *rt_opt)
                                    {
                                        self.sema.unify_type_expr(
                                            pte_i,
                                            rt_i,
                                            &ti_gens,
                                            &mut ti_inf_t,
                                            &mut ti_inf_c,
                                            ti_mod,
                                            None,
                                        );
                                    }
                                }
                                if let Some(target_ty) = self.try_resolve_under(
                                    &ti_target, ti_mod, None, None, &ti_inf_t, &ti_inf_c,
                                ) && !self.sema.types.is_unsized(target_ty)
                                {
                                    return Some(target_ty);
                                }
                            }
                        }
                    }
                }
            } else if !shadowed_by_local
                && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            {
                let (tpl_mod, tpl_generics, typed_params) = {
                    let tpl = &self.sema.generic_fns[gfid.0 as usize];
                    let ps: Vec<TypeExpr> = tpl
                        .decl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { pat, ty, .. }
                                if !matches!(
                                    &pat.kind,
                                    PatKind::Ident { name: pn, .. } if pn == "self"
                                ) =>
                            {
                                Some(ty.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    (tpl.mod_id, tpl.decl.generics.clone(), ps)
                };
                let mut subst = SubstEnv::default();
                for (gp, arg) in tpl_generics.iter().zip(ty_args.iter()) {
                    if let GenericParam::Type { name: gname, .. } = gp
                        && let GenericArg::Type(te) = arg
                        && !type_expr_has_infer(te)
                        && let Ok(tid) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        subst.types.insert(gname.clone(), tid);
                    }
                }
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    if !matches!(a.kind, ExprKind::Closure { .. })
                        && let Some(aty) = self.quick_infer_expr_ty(a)
                    {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &tpl_generics,
                            &mut subst.types,
                            &mut subst.consts,
                            tpl_mod,
                            None,
                        );
                    }
                }
                let mut saved_subst = core::mem::take(&mut self.sema.subst_stack);
                self.sema.push_subst(subst);
                let mut hint_found = None;
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    if !type_expr_has_infer(pte)
                        && let Ok(pt) = self.sema.resolve_type(pte, tpl_mod, None)
                    {
                        core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                        let u = self.unwrap_var_use(a, name, pt);
                        core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                        if let Some(t) = u {
                            hint_found = Some(t);
                            break;
                        }
                    }
                    if let ExprKind::Tuple(tup_es) = &a.kind
                        && expr_mentions_ident(a, name)
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty()
                        && let Some(GenericParam::Type {
                            trait_bound_args, ..
                        }) = tpl_generics.iter().find(
                            |g| matches!(g, GenericParam::Type { name: gn, .. } if gn == &psegs[0]),
                        )
                    {
                        self.sema.sync_trait_impl_index();
                        for (tpath, bt_args) in trait_bound_args {
                            let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                                continue;
                            };
                            let mut resolved_bt_args = Vec::with_capacity(bt_args.len());
                            let mut all_bt_ok = true;
                            for ga in bt_args {
                                if let GenericArg::Type(ate) = ga
                                    && let Ok(at) = self.sema.resolve_type(ate, tpl_mod, None)
                                {
                                    resolved_bt_args.push(at);
                                } else {
                                    all_bt_ok = false;
                                    break;
                                }
                            }
                            if !all_bt_ok || resolved_bt_args.is_empty() {
                                continue;
                            }
                            let idxs = self
                                .sema
                                .trait_impls_by_trait
                                .get(&btid)
                                .cloned()
                                .unwrap_or_default();
                            for ti_idx in idxs {
                                let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                    let imp = &self.sema.trait_impls[ti_idx];
                                    let targs = imp
                                        .block
                                        .trait_path
                                        .as_ref()
                                        .map(|(_, a)| a.clone())
                                        .unwrap_or_default();
                                    (
                                        imp.mod_id,
                                        imp.block.generics.clone(),
                                        imp.block.target.clone(),
                                        targs,
                                    )
                                };
                                let TypeExprKind::Tuple(imp_tup) = &imp_target.kind else {
                                    continue;
                                };
                                if imp_tup.len() != tup_es.len()
                                    || imp_targs.len() != resolved_bt_args.len()
                                {
                                    continue;
                                }
                                let mut t_inf = BTreeMap::new();
                                let mut c_inf = BTreeMap::new();
                                for (ita, &rty) in imp_targs.iter().zip(resolved_bt_args.iter()) {
                                    if let GenericArg::Type(ite) = ita {
                                        self.sema.unify_type_expr(
                                            ite, rty, &imp_gens, &mut t_inf, &mut c_inf, imp_mod,
                                            None,
                                        );
                                    }
                                }
                                for (ae, te_i) in tup_es.iter().zip(imp_tup.iter()) {
                                    if expr_mentions_ident(ae, name)
                                        && let Some(elem_ty) = self.try_resolve_under(
                                            te_i, imp_mod, None, None, &t_inf, &c_inf,
                                        )
                                    {
                                        core::mem::swap(
                                            &mut self.sema.subst_stack,
                                            &mut saved_subst,
                                        );
                                        let u = self.unwrap_var_use(ae, name, elem_ty);
                                        core::mem::swap(
                                            &mut self.sema.subst_stack,
                                            &mut saved_subst,
                                        );
                                        if let Some(t) = u {
                                            hint_found = Some(t);
                                            break;
                                        }
                                    }
                                }
                                if hint_found.is_some() {
                                    break;
                                }
                            }
                            if hint_found.is_some() {
                                break;
                            }
                        }
                        if hint_found.is_some() {
                            break;
                        }
                    }
                    if (self.hint_target_gid == self.sema.core_vec_gid()
                        || (self.hint_target_gid.is_none() && self.hint_prefer_slice))
                        && let Some(assoc_bounds) = match &pte.kind {
                            TypeExprKind::ImplTrait { assoc_bounds, .. } => {
                                Some(assoc_bounds.as_slice())
                            }
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                tpl_generics.iter().find_map(|g| match g {
                                    GenericParam::Type {
                                        name: gn,
                                        assoc_bounds,
                                        ..
                                    } if gn == &psegs[0] => Some(assoc_bounds.as_slice()),
                                    _ => None,
                                })
                            }
                            _ => None,
                        }
                    {
                        for (tpath, aname, ate) in assoc_bounds {
                            if matches!(
                                tpath.last().map(String::as_str),
                                Some("IntoIterator" | "Iterator")
                            ) && aname == "Item"
                                && !type_expr_has_infer(ate)
                                && let Ok(item_ty) = self.sema.resolve_type(ate, tpl_mod, None)
                                && !self.sema.types.is_unsized(item_ty)
                            {
                                let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid() {
                                    self.sema.core_vec_gid().and_then(|vgid| {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                vgid,
                                                vec![MonoArg::Type(item_ty)],
                                                a.span,
                                            )
                                            .ok()
                                    })
                                } else {
                                    Some(self.sema.types.intern_slice(item_ty))
                                };
                                if let Some(sty) = seq_ty {
                                    core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                    let u = self.unwrap_var_use(a, name, sty);
                                    core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                    if let Some(t) = u {
                                        hint_found = Some(t);
                                        break;
                                    }
                                }
                            }
                        }
                        if hint_found.is_some() {
                            break;
                        }
                    }
                    let inner_a = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => a,
                    };
                    let inner_pte = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    if self.hint_target_gid == self.sema.core_vec_gid()
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && is_var_path(inner_a, name)
                        && let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &inner_pte.kind
                        && psegs.len() == 1
                        && pargs.is_empty() && let Some(GenericParam::Type {
                        trait_bounds,
                        ..
                    }) = tpl_generics.iter().find(
                        |g| matches!(g, GenericParam::Type { name: gn, .. } if gn == &psegs[0]),
                    ) {
                        self.sema.sync_trait_impl_index();
                        for tpath in trait_bounds {
                            let Some(btid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                                continue;
                            };
                            let Some(idxs) = self.sema.trait_impls_by_trait.get(&btid).cloned()
                            else {
                                continue;
                            };
                            let mut uniq_vec: Option<TypeId> = None;
                            let mut multi = false;
                            for ti_idx in idxs {
                                let (imp_mod, imp_gens, imp_target) = {
                                    let imp = &self.sema.trait_impls[ti_idx];
                                    (
                                        imp.mod_id,
                                        imp.block.generics.clone(),
                                        imp.block.target.clone(),
                                    )
                                };
                                if !imp_gens.is_empty() {
                                    continue;
                                }
                                let Ok(rt) = self.sema.resolve_type(&imp_target, imp_mod, None)
                                else {
                                    continue;
                                };
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&rt)
                                    .is_some_and(|(g, _)| *g == vgid)
                                {
                                    if let Some(prev) = uniq_vec {
                                        if prev != rt {
                                            multi = true;
                                            break;
                                        }
                                    } else {
                                        uniq_vec = Some(rt);
                                    }
                                }
                            }
                            if !multi && let Some(vty) = uniq_vec {
                                hint_found = Some(vty);
                                break;
                            }
                        }
                        if hint_found.is_some() {
                            break;
                        }
                    }
                    if let ExprKind::Closure { params, body, .. } = &inner_a.kind {
                        let fn_bound_opt = match &inner_pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb),
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                tpl_generics.iter().find_map(|g| match g {
                                    GenericParam::Type {
                                        name: gname,
                                        fn_bound: Some(fb),
                                        ..
                                    } if gname == &psegs[0] => Some(fb),
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        if let Some(fb) = fn_bound_opt {
                            if let Some(ret_te) = fb.ret.as_ref()
                                && let Ok(rt) = self.sema.resolve_type(ret_te, tpl_mod, None)
                            {
                                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                let u = self.unwrap_var_use(body, name, rt);
                                core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                                if let Some(t) = u {
                                    hint_found = Some(t);
                                    break;
                                }
                            }
                            let mark = self.hint_env.len();
                            for (cp, p_te) in params.iter().zip(fb.params.iter()) {
                                if let Ok(pt) = self.sema.resolve_type(p_te, tpl_mod, None) {
                                    self.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                            let saved_inf_ret = self.is_inferring_ret;
                            self.is_inferring_ret = true;
                            let found = self.scan_expr_for_var_hint(name, body);
                            self.is_inferring_ret = saved_inf_ret;
                            core::mem::swap(&mut self.sema.subst_stack, &mut saved_subst);
                            self.hint_env.truncate(mark);
                            if found.is_some() {
                                hint_found = found;
                                break;
                            }
                        }
                    }
                }
                self.sema.subst_stack = saved_subst;
                if hint_found.is_some() {
                    return hint_found;
                }
            } else if segs.len() >= 2
                && !matches!(segs.last().map(String::as_str), Some("from" | "try_from"))
                && let Some(recv_ty) = if !parent_ty_args.is_empty() {
                    let pte = TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: segs[..segs.len() - 1].to_vec(),
                            args: parent_ty_args.clone(),
                        },
                        span: callee.span,
                    };
                    self.sema.resolve_type(&pte, self.mod_id, self.self_ty).ok()
                } else {
                    self.sema.resolve_type_path_or_assoc(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                }
                && let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) = {
                    let mname = segs.last().unwrap();
                    let mut m_found = None;
                    if segs.len() == 2
                        && let Some(shints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        for (btid, bargs) in &shints {
                            if !bargs.is_empty()
                                && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                    recv_ty,
                                    mname,
                                    Some(*btid),
                                    bargs,
                                )
                            {
                                m_found = Some(m);
                                break;
                            }
                        }
                    }
                    if m_found.is_none()
                        && let Some(thints) = self.ty_trait_bound_hints.get(&recv_ty).cloned()
                    {
                        for (btid, bargs) in &thints {
                            if !bargs.is_empty()
                                && let Some(m) = self.sema.find_trait_impl_method_with_trait_args(
                                    recv_ty,
                                    mname,
                                    Some(*btid),
                                    bargs,
                                )
                            {
                                m_found = Some(m);
                                break;
                            }
                        }
                    }
                    m_found.or_else(|| self.sema.find_trait_impl_method(recv_ty, mname, None))
                }
            {
                let typed_params: Vec<TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { pat, ty, .. }
                            if !matches!(
                                &pat.kind,
                                PatKind::Ident { name: pn, .. } if pn == "self"
                            ) =>
                        {
                            Some(ty.clone())
                        }
                        _ => None,
                    })
                    .collect();
                self.sema.push_subst(imp_subst);
                let mut hint_found = None;
                for (a, pte) in args.iter().zip(typed_params.iter()) {
                    if !type_expr_has_infer(pte)
                        && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(recv_ty))
                        && let Some(t) = self.unwrap_var_use(a, name, pt)
                    {
                        hint_found = Some(t);
                        break;
                    }
                }
                self.sema.pop_subst();
                if hint_found.is_some() {
                    return hint_found;
                }
            } else if let Some((enum_ty, v_idx)) =
                self.sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
            {
                for (a, fi) in args.iter().zip(et.variants[v_idx].fields.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                        return Some(t);
                    }
                }
            } else if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                && st.is_tuple
            {
                for (a, fi) in args.iter().zip(st.fields.iter()) {
                    if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                        return Some(t);
                    }
                }
            }
        }
        for a in args {
            if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                return Some(t);
            }
        }
        self.scan_expr_for_var_hint(name, callee)
    }

    #[inline(never)]
    fn scan_method_call_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
        receiver: &Expr,
        method: &String,
        method_ty_args: &[GenericArg],
        args: &[Expr],
    ) -> Option<TypeId> {
        if matches!(method.as_str(), "map" | "flat_map" | "filter_map")
            && args.len() == 1
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpta,
                ty_args: fta,
            } = &args[0].kind
            && fpta.is_empty()
            && fta.is_empty()
        {
            let mut cur_r = receiver;
            while let ExprKind::MethodCall {
                receiver: cr,
                method: cm,
                args: ca,
                ..
            } = &cur_r.kind
                && ca.is_empty()
                && matches!(cm.as_str(), "copied" | "cloned")
            {
                cur_r = cr;
            }
            if let ExprKind::MethodCall {
                receiver: ir,
                method: im,
                args: ia,
                ..
            } = &cur_r.kind
                && ia.is_empty()
                && matches!(im.as_str(), "into_iter" | "iter" | "iter_mut")
                && is_var_path(ir, name)
            {
                let param0 = self
                    .sema
                    .resolve_fn_path(fsegs, self.mod_id, self.self_ty)
                    .and_then(|fid| {
                        let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                        (ps.len() == 1).then(|| ps[0])
                    })
                    .or_else(|| {
                        (fsegs.len() >= 2)
                            .then(|| {
                                let ty = self.sema.resolve_type_path(
                                    &fsegs[..fsegs.len() - 1],
                                    self.mod_id,
                                    self.self_ty,
                                )?;
                                let fid =
                                    self.sema.get_inherent_method(ty, fsegs.last().unwrap())?;
                                let ps = &self.sema.fn_sigs[fid.0 as usize].params;
                                (ps.len() == 1).then(|| ps[0])
                            })
                            .flatten()
                    });
                if let Some(p0_raw) = param0 {
                    let elem = if im == "into_iter" {
                        p0_raw
                    } else {
                        self.sema.types.deref_inner(p0_raw).unwrap_or(p0_raw)
                    };
                    if !self.sema.types.is_unsized(elem) {
                        if self.hint_target_gid.is_none()
                            && matches!(im.as_str(), "iter" | "iter_mut")
                        {
                            let sl = self.sema.types.intern_slice(elem);
                            return Some(self.sema.types.intern_ref(im == "iter_mut", sl));
                        }
                        if let Some(vgid) = self.sema.core_vec_gid()
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem)],
                                expr.span,
                            )
                        {
                            return Some(vt);
                        }
                    }
                }
            }
        }
        // Iterator adapter/consumer closure body scanning (e.g. `chars.filter(...).take_while(...).all(|c| c.to_digit(base).is_some())`):
        // bind the unannotated closure parameter from `infer_for_iter_elem_ty(receiver)` so method calls on it resolve.
        if matches!(
            method.as_str(),
            "all"
                | "any"
                | "find"
                | "find_map"
                | "position"
                | "rposition"
                | "for_each"
                | "map"
                | "flat_map"
                | "filter_map"
                | "filter"
                | "take_while"
                | "skip_while"
        ) && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && cparams[0].ty.is_none()
            && !pat_binds_name(&cparams[0].pat, name)
            && expr_mentions_ident(cbody, name)
            && let Some(elem_ty) = self.infer_for_iter_elem_ty(receiver, false).or_else(|| {
                matches!(
                    method.as_str(),
                    "filter" | "take_while" | "skip_while" | "inspect"
                )
                .then_some(self.rpit_iter_item)
                .flatten()
            })
        {
            let pty = if matches!(
                method.as_str(),
                "filter" | "find" | "take_while" | "skip_while"
            ) {
                self.sema.types.intern_ref(false, elem_ty)
            } else {
                elem_ty
            };
            let mark = self.hint_env.len();
            self.push_pat_hint_bindings(&cparams[0].pat, pty, name);
            let saved_inf_ret = self.is_inferring_ret;
            self.is_inferring_ret = true;
            let found = self.scan_expr_for_var_hint(name, cbody);
            self.is_inferring_ret = saved_inf_ret;
            self.hint_env.truncate(mark);
            if found.is_some() {
                return found;
            }
        }
        if method == "into_iter"
            && args.is_empty()
            && is_var_path(receiver, name)
            && let Some(ih) = self.rpit_iter_item
        {
            if !self.sema.types.is_unsized(ih)
                && self
                    .hint_target_gid
                    .is_some_and(|g| Some(g) == self.sema.core_vec_gid())
                && let Some(vgid) = self.sema.core_vec_gid()
                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                    vgid,
                    vec![MonoArg::Type(ih)],
                    expr.span,
                )
            {
                return Some(vt);
            }
            return Some(self.sema.types.intern_slice(ih));
        }
        if let ExprKind::Unary {
            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
            expr: inner,
        } = &receiver.kind
            && let ExprKind::Index { base, index } = &inner.kind
            && is_var_path(base, name)
            && matches!(index.kind, ExprKind::Range { .. })
        {
            let is_mut = *op == UnaryOp::AddrOfMut;
            let cands = [
                TY_U8, TY_I8, TY_U16, TY_I16, TY_U32, TY_I32, TY_U64, TY_I64, TY_USIZE, TY_ISIZE,
            ];
            let mut found_elem: Option<TypeId> = None;
            for &et in &cands {
                let sl = self.sema.types.intern_slice(et);
                let ref_sl = self.sema.types.intern_ref(is_mut, sl);
                if self
                    .sema
                    .find_trait_impl_method(ref_sl, method, None)
                    .is_some()
                {
                    if found_elem.is_some() {
                        found_elem = None;
                        break;
                    }
                    found_elem = Some(et);
                }
            }
            if let Some(et) = found_elem {
                return Some(self.sema.types.intern_slice(et));
            }
        }
        if method == "unwrap_or"
            && args.len() == 1
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
            && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
            && let Some(sv) = et
                .variants
                .iter()
                .find(|v| (v.name == "Some" || v.name == "Ok") && v.fields.len() == 1)
            && let Some(t) = self.unwrap_var_use(&args[0], name, sv.fields[0].ty)
        {
            return Some(t);
        }
        if matches!(
            method.as_str(),
            "to_digit" | "from_str_radix" | "rotate_left" | "rotate_right" | "pow"
        ) && args.len() == 1
            && (!matches!(method.as_str(), "rotate_left" | "rotate_right")
                || self.quick_infer_expr_ty(receiver).is_none_or(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    self.sema.types.is_int(inner)
                }))
            && let Some(t) = self.unwrap_var_use(&args[0], name, TY_U32)
        {
            return Some(t);
        }
        if matches!(
            method.as_str(),
            "split_at"
                | "split_at_mut"
                | "split_at_checked"
                | "split_at_unchecked"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
                | "rotate_left"
                | "rotate_right"
                | "skip"
                | "take"
                | "nth"
                | "repeat"
        ) && args.len() == 1
            && (!matches!(method.as_str(), "rotate_left" | "rotate_right")
                || self.quick_infer_expr_ty(receiver).is_some_and(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    !self.sema.types.is_int(inner)
                }))
            && (!method.starts_with("split_at")
                || match self.quick_infer_expr_ty(receiver) {
                    None => true,
                    Some(rty) => {
                        let mut cur = rty;
                        while let Some(inner) = self.sema.types.deref_inner(cur) {
                            cur = inner;
                        }
                        matches!(
                            self.sema.types.get(cur),
                            TypeKind::Slice(_) | TypeKind::Array { .. } | TypeKind::Str
                        ) || self.sema.vec_elem_ty(cur).is_some()
                            || self.sema.is_string_ty(cur)
                    }
                })
            && let Some(t) = self.unwrap_var_use(&args[0], name, TY_USIZE)
        {
            return Some(t);
        }
        if method == "insert"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(ogid) = self.sema.core_option_gid()
            && self.hint_target_gid == Some(ogid)
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(ot);
        }
        if method == "insert"
            && args.len() == 2
            && is_var_path(receiver, name)
            && let Some(vgid) = self.sema.core_vec_gid()
            && self.hint_target_gid == Some(vgid)
            && let Some(et) = self.quick_infer_expr_ty(&args[1])
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        // General trait/inherent method-call argument unifier for `self.hint_target_gid`
        // (e.g. `let mut opt = None; opt.set_once(val, span)` or `let mut m = LiteMap::new(); m.try_append(k, v)`).
        if !args.is_empty()
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid
        {
            let eff_gid = self.unwrap_generic_type_alias(tgid);
            let mut arg_tys: Vec<Option<TypeId>> = Vec::with_capacity(args.len());
            let mut any_arg_ty = false;
            for a in args {
                let t = if is_untyped_int_expr(a) || is_untyped_float_expr(a) {
                    None
                } else {
                    self.quick_infer_expr_ty(a)
                };
                if t.is_some() {
                    any_arg_ty = true;
                }
                arg_tys.push(t);
            }
            if any_arg_ty {
                self.sema.sync_trait_impl_index();
                let ti_cands = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(eff_gid, method.clone()))
                    .cloned()
                    .unwrap_or_default();
                for ti_idx in ti_cands {
                    let (imp_mod, imp_gens, imp_target) = {
                        let imp = &self.sema.trait_impls[ti_idx];
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                        )
                    };
                    let Some((fdecl, _, fn_mod, _)) =
                        self.sema.lookup_trait_impl_or_default_method(
                            &self.sema.trait_impls[ti_idx],
                            method,
                        )
                    else {
                        continue;
                    };
                    let param_tes: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .skip(1)
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    if param_tes.len() != args.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (pte, &aty_opt) in param_tes.iter().zip(arg_tys.iter()) {
                        if let Some(aty) = aty_opt {
                            self.sema.unify_type_expr(
                                pte, aty, &imp_gens, &mut inf_t, &mut inf_c, fn_mod, None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(resolved) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                    {
                        return Some(resolved);
                    }
                }
                self.sema.sync_generic_impl_index();
                let gi_cands = self
                    .sema
                    .generic_impl_by_gid_method
                    .get(&(eff_gid, method.clone()))
                    .cloned()
                    .unwrap_or_default();
                for (gi_idx, item_idx) in gi_cands {
                    let (imp_mod, imp_gens, imp_target, fdecl) = {
                        let imp = &self.sema.generic_impls[gi_idx];
                        let ItemKind::Fn(f) = &imp.block.items[item_idx].kind else {
                            continue;
                        };
                        (
                            imp.mod_id,
                            imp.block.generics.clone(),
                            imp.block.target.clone(),
                            f.clone(),
                        )
                    };
                    let param_tes: Vec<&TypeExpr> = fdecl
                        .params
                        .iter()
                        .skip(1)
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    if param_tes.len() != args.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (pte, &aty_opt) in param_tes.iter().zip(arg_tys.iter()) {
                        if let Some(aty) = aty_opt {
                            self.sema.unify_type_expr(
                                pte, aty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                    // When `tgid` is a generic type alias (e.g. `type FxIndexSet<V> = IndexSet<V, FxBuildHasher>`),
                    // resolve through the alias FIRST by mapping `imp_target` positional args onto the alias target,
                    // BEFORE filling `eff_gid`'s own defaults (like `RandomState`) which would shadow the alias's fixed args.
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && tgid != eff_gid
                        && let (alias_mod, alias_gens, GenericTypeKind::Alias(aliased_te)) = {
                            let atpl = &self.sema.generic_types[tgid.0 as usize];
                            (atpl.mod_id, atpl.generics.clone(), atpl.kind.clone())
                        }
                    {
                        let mut alias_inf_t = inf_t.clone();
                        let mut alias_inf_c = inf_c.clone();
                        if let (
                            TypeExprKind::Path {
                                args: imp_targs, ..
                            },
                            TypeExprKind::Path {
                                args: alias_targs, ..
                            },
                        ) = (&imp_target.kind, &aliased_te.kind)
                        {
                            for (ita, ata) in imp_targs.iter().zip(alias_targs.iter()) {
                                if let (GenericArg::Type(ite), GenericArg::Type(ate)) = (ita, ata)
                                    && let Some(resolved_t) = self
                                        .try_resolve_under(ite, imp_mod, None, None, &inf_t, &inf_c)
                                {
                                    self.sema.unify_type_expr(
                                        ate,
                                        resolved_t,
                                        &alias_gens,
                                        &mut alias_inf_t,
                                        &mut alias_inf_c,
                                        alias_mod,
                                        None,
                                    );
                                }
                            }
                        }
                        let mut alias_args = Vec::with_capacity(alias_gens.len());
                        for gp in &alias_gens {
                            match gp {
                                GenericParam::Type { name: gpn, .. } => {
                                    if let Some(&ty) = alias_inf_t.get(gpn) {
                                        alias_args.push(MonoArg::Type(ty));
                                    }
                                }
                                GenericParam::Const { name: gpn, .. } => {
                                    if let Some(&(v, _)) = alias_inf_c.get(gpn) {
                                        alias_args.push(MonoArg::Const(v));
                                    }
                                }
                            }
                        }
                        if alias_args.len() == alias_gens.len()
                            && let Ok(resolved) = self
                                .sema
                                .instantiate_generic_type_mono(tgid, alias_args, expr.span)
                        {
                            return Some(resolved);
                        }
                    }
                    // Fill default type parameters from the generic type template by position
                    // (e.g. `struct LiteMap<K, V, R = Vec<(K, V)>>` vs `impl<K, V, S> LiteMap<K, V, S>`).
                    if !inf_t.is_empty() || !inf_c.is_empty() {
                        let (t_mod, t_gens) = {
                            let tpl = &self.sema.generic_types[eff_gid.0 as usize];
                            (tpl.mod_id, tpl.generics.clone())
                        };
                        let target_args: &[GenericArg] = match &imp_target.kind {
                            TypeExprKind::Path { args, .. } => args.as_slice(),
                            _ => &[],
                        };
                        let mut sub = SubstEnv {
                            types: inf_t.clone(),
                            consts: inf_c.clone(),
                            ..SubstEnv::default()
                        };
                        for (j, gp) in t_gens.iter().enumerate() {
                            if let GenericParam::Type {
                                name: gp_name,
                                default,
                                ..
                            } = gp
                            {
                                let pos_param_name = target_args.get(j).and_then(|ga| match ga {
                                    GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Path { segs, args },
                                        ..
                                    }) if segs.len() == 1 && args.is_empty() => Some(&segs[0]),
                                    _ => None,
                                });
                                if let Some(ap) = pos_param_name
                                    && let Some(&resolved_t) = inf_t.get(ap)
                                {
                                    sub.types.insert(gp_name.clone(), resolved_t);
                                } else if let Some(GenericArg::Type(ate)) = target_args.get(j)
                                    && let Some(rt) = self
                                        .try_resolve_under(ate, imp_mod, None, None, &inf_t, &inf_c)
                                {
                                    sub.types.insert(gp_name.clone(), rt);
                                } else if let Some(def_te) = default
                                    && !sub.types.contains_key(gp_name)
                                {
                                    self.sema.push_subst(sub.clone());
                                    let dt = self.sema.resolve_type(def_te, t_mod, None).ok();
                                    self.sema.pop_subst();
                                    if let Some(dt) = dt {
                                        sub.types.insert(gp_name.clone(), dt);
                                        inf_t.insert(gp_name.clone(), dt);
                                        if let Some(ap) = pos_param_name
                                            && imp_gens.iter().any(|ig| {
                                                matches!(ig, GenericParam::Type { name, .. } if name == ap)
                                            })
                                        {
                                            inf_t.entry(ap.clone()).or_insert(dt);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(resolved) =
                            self.try_resolve_under(&imp_target, imp_mod, None, None, &inf_t, &inf_c)
                        {
                            return Some(resolved);
                        }
                        if tgid != eff_gid
                            && let (alias_mod, alias_gens, GenericTypeKind::Alias(aliased_te)) = {
                                let atpl = &self.sema.generic_types[tgid.0 as usize];
                                (atpl.mod_id, atpl.generics.clone(), atpl.kind.clone())
                            }
                        {
                            let mut alias_args = Vec::with_capacity(alias_gens.len());
                            for gp in &alias_gens {
                                match gp {
                                    GenericParam::Type { name: gpn, .. } => {
                                        if let Some(&ty) = inf_t.get(gpn) {
                                            alias_args.push(MonoArg::Type(ty));
                                        }
                                    }
                                    GenericParam::Const { name: gpn, .. } => {
                                        if let Some(&(v, _)) = inf_c.get(gpn) {
                                            alias_args.push(MonoArg::Const(v));
                                        }
                                    }
                                }
                            }
                            if alias_args.len() == alias_gens.len()
                                && let Ok(resolved) = self
                                    .sema
                                    .instantiate_generic_type_mono(tgid, alias_args, expr.span)
                            {
                                return Some(resolved);
                            }
                            if let Some(resolved) = self.try_resolve_under(
                                &aliased_te,
                                alias_mod,
                                None,
                                None,
                                &inf_t,
                                &inf_c,
                            ) {
                                return Some(resolved);
                            }
                        }
                    }
                }
            }
        }
        if method == "map"
            && args.len() == 1
            && let ExprKind::Array(es) = &receiver.kind
            && es.iter().any(|e| expr_mentions_ident(e, name))
            && let ExprKind::Path {
                segs: fsegs,
                parent_ty_args: fpta,
                ty_args: fta,
            } = &args[0].kind
            && fpta.is_empty()
            && fta.is_empty()
            && fsegs.len() == 2
            && matches!(
                fsegs[1].as_str(),
                "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
            )
            && let Some(int_ty) = self.sema.resolve_type_path(&fsegs[..1], self.mod_id, None)
            && self.sema.types.is_int(int_ty)
        {
            let nb = self.sema.types.size_of(int_ty);
            let arr_ty = self.sema.types.intern_array(TY_U8, nb);
            for e in es {
                if expr_mentions_ident(e, name)
                    && let Some(t) = self.unwrap_var_use(e, name, arr_ty)
                {
                    return Some(t);
                }
            }
        }
        if method == "push"
            && args.len() == 1
            && let ExprKind::Index { base, index } = &receiver.kind
            && is_var_path(base, name)
            && let Some(tgid) = self.hint_target_gid
            && self.sema.generic_types[tgid.0 as usize].generics.len() == 2
            && let Some(idx_ty) = self.quick_infer_expr_ty(index)
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && !self.sema.types.is_unsized(idx_ty)
            && !self.sema.types.is_unsized(et)
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(inner_vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
            && let Ok(iv_ty) = self.sema.instantiate_generic_type_mono(
                tgid,
                vec![MonoArg::Type(idx_ty), MonoArg::Type(inner_vt)],
                expr.span,
            )
        {
            return Some(iv_ty);
        }
        if method == "push"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid.or_else(|| {
                (!self.in_pat_hint_scan)
                    .then(|| self.sema.core_vec_gid())
                    .flatten()
            })
            && self.sema.generic_types[tgid.0 as usize].generics.len() == 1
            && !matches!(
                self.sema.generic_types[tgid.0 as usize].name.as_str(),
                "ManuallyDrop"
                    | "MaybeUninit"
                    | "UnsafeCell"
                    | "Cell"
                    | "RefCell"
                    | "Box"
                    | "Rc"
                    | "Arc"
                    | "Pin"
                    | "Option"
                    | "Result"
            )
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && !self.sema.types.is_unsized(et)
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(tgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        if method == "extend"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(raw_et) = self.infer_for_iter_elem_ty(&args[0], false)
        {
            let et = if matches!(
                &args[0].kind,
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: inner,
                } if matches!(inner.kind, ExprKind::Array(_) | ExprKind::ArrayRepeat { .. })
            ) && let Some(inner_t) = self.sema.types.deref_inner(raw_et)
                && !self.sema.types.is_unsized(inner_t)
                && !self.sema.type_is_non_copy_for_capture(inner_t)
            {
                inner_t
            } else {
                raw_et
            };
            let target_gid = self.hint_target_gid.or_else(|| self.sema.core_vec_gid());
            if let Some(tgid) = target_gid
                && {
                    let base_gid = self.unwrap_generic_type_alias(tgid);
                    matches!(
                        self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                        "Vec"
                            | "HashSet"
                            | "BTreeSet"
                            | "VecDeque"
                            | "BinaryHeap"
                            | "IndexSet"
                            | "UnordSet"
                    )
                }
            {
                let (tmod, tgens) = {
                    let tpl = &self.sema.generic_types[tgid.0 as usize];
                    (tpl.mod_id, tpl.generics.clone())
                };
                let mut margs = vec![MonoArg::Type(et)];
                let mut ok = true;
                for gp in tgens.iter().skip(1) {
                    if let GenericParam::Type {
                        default: Some(def_te),
                        ..
                    } = gp
                        && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
                    {
                        margs.push(MonoArg::Type(dt));
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok
                    && let Ok(ct) = self
                        .sema
                        .instantiate_generic_type_mono(tgid, margs, expr.span)
                {
                    return Some(ct);
                }
            }
        }
        if method == "chain"
            && args.len() == 1
            && let Some(tgid) = self.hint_target_gid
            && let Some(raw_iter_elem) = self.infer_for_iter_elem_ty(receiver, false)
        {
            let is_iter_call = matches!(
                &args[0].kind,
                ExprKind::MethodCall {
                    receiver: ir,
                    method: im,
                    args: ia,
                    ..
                } if matches!(im.as_str(), "iter" | "iter_mut") && ia.is_empty() && is_var_path(ir, name)
            );
            let is_into_iter = is_var_path(&args[0], name)
                || matches!(
                    &args[0].kind,
                    ExprKind::MethodCall {
                        receiver: ir,
                        method: im,
                        args: ia,
                        ..
                    } if im == "into_iter" && ia.is_empty() && is_var_path(ir, name)
                );
            if is_iter_call || is_into_iter {
                let elem_ty = if is_iter_call {
                    self.sema
                        .types
                        .deref_inner(raw_iter_elem)
                        .unwrap_or(raw_iter_elem)
                } else {
                    raw_iter_elem
                };
                let base_gid = self.unwrap_generic_type_alias(tgid);
                if matches!(
                    self.sema.generic_types[base_gid.0 as usize].name.as_str(),
                    "Option"
                        | "Vec"
                        | "HashSet"
                        | "BTreeSet"
                        | "VecDeque"
                        | "IndexSet"
                        | "UnordSet"
                ) && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                    tgid,
                    vec![MonoArg::Type(elem_ty)],
                    expr.span,
                ) {
                    return Some(ct);
                }
            }
        }
        if method == "extend_from_slice"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(vgid) = self.sema.core_vec_gid()
            && self.hint_target_gid.is_none_or(|g| {
                g == vgid || self.sema.generic_types[g.0 as usize].name == "ManuallyDrop"
            })
            && let Some(at) = self.quick_infer_expr_ty(&args[0])
            && let Some(inner) = self.sema.types.deref_inner(at)
            && let Some(et) =
                self.sema
                    .vec_elem_ty(inner)
                    .or_else(|| match self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    })
            && let Ok(vt) =
                self.sema
                    .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(vt);
        }
        if method == "clone_from"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(at) = self.quick_infer_expr_ty(&args[0])
            && let Some(inner) = self.sema.types.deref_inner(at)
        {
            return Some(inner);
        }
        if method == "unwrap_or"
            && args.len() == 1
            && !is_untyped_int_expr(&args[0])
            && !is_untyped_float_expr(&args[0])
            && (is_var_path(receiver, name)
                || matches!(
                    &receiver.kind,
                    ExprKind::MethodCall {
                        receiver: inner_r,
                        method: inner_m,
                        args: inner_a,
                        ..
                    } if matches!(inner_m.as_str(), "take" | "cloned" | "copied")
                        && inner_a.is_empty()
                        && is_var_path(inner_r, name)
                ))
            && let Some(ogid) = self.sema.core_option_gid()
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(et)], expr.span)
        {
            return Some(ot);
        }
        if method == "insert"
            && args.len() == 1
            && is_var_path(receiver, name)
            && let Some(tgid) = self.hint_target_gid
            && Some(self.unwrap_generic_type_alias(tgid)) != self.sema.core_option_gid()
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && !self.sema.types.is_unsized(et)
        {
            let (tmod, tgens) = {
                let tpl = &self.sema.generic_types[tgid.0 as usize];
                (tpl.mod_id, tpl.generics.clone())
            };
            let mut margs = vec![MonoArg::Type(et)];
            let mut ok = !tgens.is_empty();
            for gp in tgens.iter().skip(1) {
                if let GenericParam::Type {
                    default: Some(def_te),
                    ..
                } = gp
                    && let Ok(dt) = self.sema.resolve_type(def_te, tmod, None)
                {
                    margs.push(MonoArg::Type(dt));
                } else {
                    ok = false;
                    break;
                }
            }
            if ok
                && let Ok(ct) = self
                    .sema
                    .instantiate_generic_type_mono(tgid, margs, expr.span)
            {
                return Some(ct);
            }
        }
        if is_var_path(receiver, name)
            && !args.is_empty()
            && args
                .iter()
                .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
            && let Some(tgid) = self.hint_target_gid
        {
            let eff_tgid = self.unwrap_generic_type_alias(tgid);
            if let Some((_, imp, fdecl, _)) = self
                .sema
                .find_generic_impl_for_type_template(eff_tgid, method)
            {
                let typed_params: Vec<TypeExpr> = fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty.clone()),
                        _ => None,
                    })
                    .collect();
                if typed_params.len() == args.len() {
                    let mut all_gens = imp.block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !matches!(a.kind, ExprKind::Closure { .. })
                            && let Some(at) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte, at, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                            if let TypeExprKind::ImplTrait {
                                bounds,
                                bound_args,
                                assoc_bounds,
                            } = &pte.kind
                                && (!bound_args.is_empty() || !assoc_bounds.is_empty())
                            {
                                let synth = format!("__hint_it_{}", inf_t.len());
                                all_gens.push(GenericParam::Type {
                                    name: synth.clone(),
                                    trait_bounds: bounds.clone(),
                                    trait_bound_args: bound_args.clone(),
                                    assoc_bounds: assoc_bounds.clone(),
                                    fn_bound: None,
                                    default: None,
                                    span: pte.span,
                                });
                                inf_t.insert(synth, at);
                            }
                        }
                    }
                    self.propagate_trait_bound_args(&all_gens, &mut inf_t, &mut inf_c, imp.mod_id);
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &a.kind
                        else {
                            continue;
                        };
                        let fb_opt: Option<FnBound> = match &pte.kind {
                            TypeExprKind::ImplFn(fb) => Some(fb.clone()),
                            TypeExprKind::Path { segs, args: pa }
                                if segs.len() == 1 && pa.is_empty() =>
                            {
                                all_gens.iter().find_map(|gp| match gp {
                                    GenericParam::Type {
                                        name: gn,
                                        fn_bound: Some(fb),
                                        ..
                                    } if gn == &segs[0] => Some(fb.clone()),
                                    _ => None,
                                })
                            }
                            _ => None,
                        };
                        let Some(fb) = fb_opt else {
                            continue;
                        };
                        if fb.params.len() != cparams.len() {
                            continue;
                        }
                        let cmark = self.hint_env.len();
                        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                            if let Some(pt) =
                                self.try_resolve_under(fbp, imp.mod_id, None, None, &inf_t, &inf_c)
                            {
                                self.push_pat_hint_bindings(&cp.pat, pt, name);
                            }
                        }
                        let cret = self.quick_infer_expr_ty(cbody);
                        self.hint_env.truncate(cmark);
                        if let (Some(ret_ty), Some(fb_ret)) = (cret, fb.ret.as_deref()) {
                            self.sema.unify_type_expr(
                                fb_ret, ret_ty, &all_gens, &mut inf_t, &mut inf_c, imp.mod_id, None,
                            );
                        }
                    }
                    if let Some(inst) = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    ) {
                        return Some(inst);
                    }
                }
            }
        }
        if matches!(method.as_str(), "get_or_insert" | "insert" | "replace")
            && args.len() == 1
            && let Some(ogid) = self.sema.core_option_gid()
            && self
                .hint_target_gid
                .is_none_or(|g| self.unwrap_generic_type_alias(g) == ogid)
            && let Some(et) = self.quick_infer_expr_ty(&args[0])
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(et)], expr.span)
        {
            if is_var_path(receiver, name) {
                return Some(ot);
            }
            let mut cur = receiver;
            let mut slice_depth = 0usize;
            loop {
                match &cur.kind {
                    ExprKind::Try(inner) => cur = inner,
                    ExprKind::MethodCall {
                        receiver: r2,
                        method: m2,
                        ..
                    } if matches!(
                        m2.as_str(),
                        "context" | "with_context" | "unwrap" | "expect" | "ok_or" | "ok_or_else"
                    ) =>
                    {
                        cur = r2;
                    }
                    ExprKind::MethodCall {
                        receiver: r2,
                        method: m2,
                        args: a2,
                        ..
                    } if matches!(m2.as_str(), "get" | "get_mut") && a2.len() == 1 => {
                        slice_depth += 1;
                        cur = r2;
                    }
                    ExprKind::Index { base, index }
                        if !matches!(index.kind, ExprKind::Range { .. }) =>
                    {
                        slice_depth += 1;
                        cur = base;
                    }
                    _ => break,
                }
            }
            if slice_depth > 0 && is_var_path(cur, name) {
                let mut wrapped = ot;
                for _ in 0..slice_depth {
                    wrapped = self.sema.types.intern_slice(wrapped);
                }
                return Some(wrapped);
            }
        }
        if matches!(method.as_str(), "insert" | "push")
            && !args.is_empty()
            && let ExprKind::Field {
                base: fbase,
                field: FieldName::Index(fi),
            } = &receiver.kind
            && let ExprKind::MethodCall {
                receiver: grecv,
                method: gm,
                args: gargs,
                ..
            } = &fbase.kind
            && gm == "get_or_insert_with"
            && gargs.len() == 1
            && is_var_path(grecv, name)
            && let ExprKind::Closure { body: gbody, .. } = &gargs[0].kind
            && let ExprKind::Tuple(tup_es) = &gbody.kind
            && let Some(slot_e) = tup_es.get(*fi as usize)
            && let Some(slot_gid) = self.extract_unannotated_ctor_gid(slot_e)
            && let Some(ogid) = self.sema.core_option_gid()
        {
            let mut slot_tys = Vec::with_capacity(tup_es.len());
            let mut all_ok = true;
            for (si, se) in tup_es.iter().enumerate() {
                if si == *fi as usize {
                    let arg_tys: Option<Vec<TypeId>> =
                        args.iter().map(|a| self.quick_infer_expr_ty(a)).collect();
                    let req_n = self.sema.generic_types[slot_gid.0 as usize]
                        .generics
                        .iter()
                        .filter(|g| matches!(g, GenericParam::Type { default: None, .. }))
                        .count();
                    if let Some(ats) = arg_tys
                        && ats.len() == req_n
                        && ats.iter().all(|&t| !self.sema.types.is_unsized(t))
                        && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                            slot_gid,
                            ats.into_iter().map(MonoArg::Type).collect(),
                            slot_e.span,
                        )
                    {
                        slot_tys.push(cty);
                    } else {
                        all_ok = false;
                        break;
                    }
                } else if let Some(st) = self.quick_infer_expr_ty(se)
                    && !self.sema.types.is_unsized(st)
                {
                    slot_tys.push(st);
                } else {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                let tup_ty = self.sema.types.intern_tuple(slot_tys);
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(tup_ty)],
                    expr.span,
                ) {
                    return Some(ot);
                }
            }
        }
        if method == "get_or_insert_with"
            && args.len() == 1
            && let Some(ogid) = self.sema.core_option_gid()
        {
            let mut cur = receiver;
            let mut slice_depth = 0usize;
            while let ExprKind::Index { base, index } = &cur.kind
                && !matches!(index.kind, ExprKind::Range { .. })
            {
                slice_depth += 1;
                cur = base;
            }
            if is_var_path(cur, name) {
                let ret_ty = match &args[0].kind {
                    ExprKind::Closure { body, .. } => self.quick_infer_expr_ty(body),
                    _ => self.quick_infer_expr_ty(&args[0]).and_then(|ft| {
                        match self.sema.types.get(ft) {
                            TypeKind::FnPtr(fp) => Some(fp.ret),
                            _ => None,
                        }
                    }),
                };
                if let Some(et) = ret_ty
                    && let Ok(mut ot) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(et)],
                        expr.span,
                    )
                {
                    for _ in 0..slice_depth {
                        ot = self.sema.types.intern_slice(ot);
                    }
                    return Some(ot);
                }
            }
        }
        // Infer receiver type from same-type integer methods like `min_cap.max(cap)`.
        if is_var_path(receiver, name)
            && args.len() == 1
            && matches!(
                method.as_str(),
                "min"
                    | "max"
                    | "checked_add"
                    | "checked_sub"
                    | "checked_mul"
                    | "checked_div"
                    | "checked_rem"
                    | "wrapping_add"
                    | "wrapping_sub"
                    | "wrapping_mul"
                    | "saturating_add"
                    | "saturating_sub"
                    | "saturating_mul"
                    | "overflowing_add"
                    | "overflowing_sub"
                    | "overflowing_mul"
            )
            && let Some(aty) = self.quick_infer_expr_ty(&args[0])
            && self.sema.types.is_int(aty)
        {
            return Some(aty);
        }
        // Infer `input` argument type in `rpc.call(Enum::Variant, input)` /
        // `rpc.call_failable(Enum::Variant, input)` from the variant's `Rpc<I, R>` payload.
        if matches!(method.as_str(), "call" | "call_failable")
            && args.len() == 2
            && expr_mentions_ident(&args[1], name)
        {
            let rpc_ty_opt = match &args[0].kind {
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } if parent_ty_args.is_empty() && ty_args.is_empty() => self
                    .sema
                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                        TypeKind::Enum(et) => et
                            .variants
                            .get(vidx)
                            .and_then(|v| (v.fields.len() == 1).then(|| v.fields[0].ty)),
                        _ => None,
                    }),
                ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } if cparams.len() == 1 => {
                    if let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &cbody.kind
                        && cargs.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .and_then(|(ety, vidx)| match self.sema.types.get(ety) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .get(vidx)
                                    .and_then(|v| (v.fields.len() == 1).then(|| v.fields[0].ty)),
                                _ => None,
                            })
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(rpc_ty) = rpc_ty_opt
                && let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&rpc_ty).cloned()
                && self.sema.generic_types[rgid.0 as usize].name == "Rpc"
                && let Some(&MonoArg::Type(input_ty)) = rmargs.first()
                && let Some(t) = self.unwrap_var_use(&args[1], name, input_ty)
            {
                return Some(t);
            }
        }
        // Infer argument type from known receiver method signatures (e.g.
        // `x.checked_add(rem)` or `cursor.advance(len)`).
        // Never infer hints from a receiver whose type is an unresolved
        // deferred-empty-container placeholder (e.g. `FuturesUnordered::new()`).
        let recv_is_unresolved_deferred = matches!(
            &receiver.kind,
            ExprKind::Path { segs, parent_ty_args, ty_args }
                if segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && self.lookup_local(&segs[0]).is_some_and(|(lid, _)| {
                        self.deferred_empty_vecs
                            .get(&lid)
                            .is_some_and(|d| d.resolved_ty.is_none())
                    })
        );
        if !args.is_empty()
            && !recv_is_unresolved_deferred
            && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
        {
            let mut rty = rty_raw;
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(rty).clone() {
                rty = inner;
            }
            if let Some(seq_elem) =
                self.sema
                    .vec_elem_ty(rty)
                    .or_else(|| match self.sema.types.get(rty) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => None,
                    })
                && args.len() == 1
            {
                if matches!(
                    method.as_str(),
                    "get"
                        | "get_mut"
                        | "get_unchecked"
                        | "get_unchecked_mut"
                        | "chunks"
                        | "chunks_exact"
                        | "chunks_mut"
                        | "chunks_exact_mut"
                        | "rchunks"
                        | "rchunks_exact"
                        | "rchunks_mut"
                        | "rchunks_exact_mut"
                        | "windows"
                ) && let Some(t) = self.unwrap_var_use(&args[0], name, TY_USIZE)
                {
                    return Some(t);
                }
                if method == "contains" {
                    let elem_ref = self.sema.types.intern_ref(false, seq_elem);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, elem_ref) {
                        return Some(t);
                    }
                }
                if matches!(
                    method.as_str(),
                    "starts_with" | "ends_with" | "strip_prefix" | "strip_suffix"
                ) {
                    let sl = self.sema.types.intern_slice(seq_elem);
                    let slice_ref = self.sema.types.intern_ref(false, sl);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, slice_ref) {
                        return Some(t);
                    }
                }
                if method == "extend"
                    && is_var_path(&args[0], name)
                    && self
                        .hint_target_gid
                        .is_none_or(|g| Some(g) == self.sema.core_vec_gid())
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(seq_elem)],
                        expr.span,
                    )
                {
                    return Some(vty);
                }
            }
            if args.len() == 1
                && let Some((gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "HashMap" | "BTreeMap" | "IndexMap" | "HashSet" | "BTreeSet"
                )
                && let Some(&MonoArg::Type(key_ty)) = margs.first()
            {
                if matches!(
                    method.as_str(),
                    "get"
                        | "get_mut"
                        | "get_key_value"
                        | "contains_key"
                        | "remove"
                        | "remove_entry"
                        | "contains"
                        | "take"
                ) {
                    let key_ref = self.sema.types.intern_ref(false, key_ty);
                    if let Some(t) = self.unwrap_var_use(&args[0], name, key_ref) {
                        return Some(t);
                    }
                }
                if method == "range" {
                    if is_var_path(&args[0], name)
                        && let Some(cm) = self.sema.core_mod_id
                        && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                        && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get("Range")
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(key_ty)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                    if let ExprKind::Range { start, end, .. } = &args[0].kind {
                        if let Some(s) = start
                            && let Some(t) = self.unwrap_var_use(s, name, key_ty)
                        {
                            return Some(t);
                        }
                        if let Some(e) = end
                            && let Some(t) = self.unwrap_var_use(e, name, key_ty)
                        {
                            return Some(t);
                        }
                    }
                }
            }
            if matches!(self.sema.types.get(rty), TypeKind::Ptr { .. }) && args.len() == 1 {
                let ptr_arg_ty = match method.as_str() {
                    "add" | "sub" | "wrapping_add" | "wrapping_sub" | "byte_add" | "byte_sub" => {
                        Some(TY_USIZE)
                    }
                    "offset" | "wrapping_offset" | "byte_offset" => Some(TY_ISIZE),
                    _ => None,
                };
                if let Some(pt) = ptr_arg_ty
                    && let Some(t) = self.unwrap_var_use(&args[0], name, pt)
                {
                    return Some(t);
                }
            }
            if self.sema.types.is_int(rty)
                && args.len() == 1
                && matches!(
                    method.as_str(),
                    "checked_add"
                        | "checked_sub"
                        | "checked_mul"
                        | "checked_div"
                        | "checked_rem"
                        | "wrapping_add"
                        | "wrapping_sub"
                        | "wrapping_mul"
                        | "saturating_add"
                        | "saturating_sub"
                        | "saturating_mul"
                        | "overflowing_add"
                        | "overflowing_sub"
                        | "overflowing_mul"
                        | "min"
                        | "max"
                )
                && let Some(t) = self.unwrap_var_use(&args[0], name, rty)
            {
                return Some(t);
            }
            let peeled_dyn_rty = {
                let mut cur = rty;
                for _ in 0..5 {
                    if matches!(self.sema.types.get(cur), TypeKind::DynTrait(_)) {
                        break;
                    }
                    if let Some(inner) = self.sema.types.deref_inner(cur) {
                        cur = inner;
                    } else if let Some(bi) = self
                        .sema
                        .box_inner_ty(cur)
                        .or_else(|| self.sema.rc_inner_ty(cur))
                    {
                        cur = bi;
                    } else if let TypeKind::Struct(st) = self.sema.types.get(cur).clone()
                        && (st.name.starts_with("Pin<") || st.name.starts_with("Arc<"))
                        && let Some(f0) = st.fields.first()
                    {
                        cur = self.sema.types.deref_inner(f0.ty).unwrap_or(f0.ty);
                    } else {
                        break;
                    }
                }
                cur
            };
            let skip_inherent_for_tp_var =
                match &receiver.kind {
                    ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() => {
                        let vn = &segs[0];
                        self.type_param_vars.contains(vn)
                            && self.param_trait_bound_hints.get(vn).is_some_and(|hints| {
                                hints.iter().any(|(btid, _)| {
                                    self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                        |it| matches!(it, TraitItem::Fn(f) if f.name == *method),
                                    )
                                })
                            })
                    }
                    _ => false,
                };
            if !skip_inherent_for_tp_var
                && let Some(fid) = self
                    .sema
                    .get_inherent_method(rty, method)
                    .or_else(|| self.sema.get_inherent_method(rty_raw, method))
            {
                let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                for (a, &pt) in args.iter().zip(params.iter().skip(1)) {
                    if let Some(t) = self.unwrap_var_use(a, name, pt) {
                        return Some(t);
                    }
                }
            } else if !skip_inherent_for_tp_var
                && let TypeKind::DynTrait(dt) = self.sema.types.get(peeled_dyn_rty).clone()
                && dt.trait_id < self.sema.traits.len()
            {
                let mut traits_to_check = vec![TraitId(dt.trait_id as u32)];
                traits_to_check.extend(self.sema.collect_supertraits(TraitId(dt.trait_id as u32)));
                for tid in traits_to_check {
                    let tr_tpl = self.sema.traits[tid.0 as usize].clone();
                    if let Some(fdecl) = tr_tpl.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == *method => Some(f.clone()),
                        _ => None,
                    }) {
                        let typed_params: Vec<TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { pat, ty, .. }
                                    if !matches!(
                                        &pat.kind,
                                        PatKind::Ident { name: pn, .. } if pn == "self"
                                    ) =>
                                {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                            .collect();
                        let mut subst = SubstEnv::default();
                        let mut ti = 0usize;
                        for gp in &tr_tpl.decl.generics {
                            if let GenericParam::Type { name: gname, .. } = gp
                                && let Some(&targ) = dt.type_args.get(ti)
                            {
                                subst.types.insert(gname.clone(), targ);
                                ti += 1;
                            }
                        }
                        self.sema.push_subst(subst);
                        let mut found = None;
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !type_expr_has_infer(pte)
                                && let Ok(pt) =
                                    self.sema.resolve_type(pte, tr_tpl.mod_id, Some(rty))
                                && let Some(t) = self.unwrap_var_use(a, name, pt)
                            {
                                found = Some(t);
                                break;
                            }
                        }
                        self.sema.pop_subst();
                        if found.is_some() {
                            return found;
                        }
                    }
                }
            } else {
                let mut resolved_rty = rty;
                let mut resolved_generic = if skip_inherent_for_tp_var {
                    None
                } else {
                    self.sema.find_generic_impl_method(rty, method)
                }
                .or_else(|| {
                    if skip_inherent_for_tp_var
                        && let ExprKind::Path { segs, .. } = &receiver.kind
                        && segs.len() == 1
                        && let Some(hints) = self.param_trait_bound_hints.get(&segs[0]).cloned()
                    {
                        for (btid, bargs) in &hints {
                            if rty_raw != rty
                                && let Some(m) = self.sema.find_trait_impl_method_ex(
                                    rty_raw,
                                    method,
                                    Some(*btid),
                                    bargs,
                                    true,
                                )
                            {
                                resolved_rty = rty_raw;
                                return Some(m);
                            }
                            if let Some(m) = self.sema.find_trait_impl_method_ex(
                                rty,
                                method,
                                Some(*btid),
                                bargs,
                                true,
                            ) {
                                return Some(m);
                            }
                        }
                    }
                    if let Some(hints) = self
                        .ty_trait_bound_hints
                        .get(&rty_raw)
                        .or_else(|| self.ty_trait_bound_hints.get(&rty))
                        .cloned()
                    {
                        for (btid, bargs) in &hints {
                            if rty_raw != rty
                                && let Some(m) = self.sema.find_trait_impl_method_ex(
                                    rty_raw,
                                    method,
                                    Some(*btid),
                                    bargs,
                                    true,
                                )
                            {
                                resolved_rty = rty_raw;
                                return Some(m);
                            }
                            if let Some(m) = self.sema.find_trait_impl_method_ex(
                                rty,
                                method,
                                Some(*btid),
                                bargs,
                                true,
                            ) {
                                return Some(m);
                            }
                        }
                    }
                    self.sema.find_trait_impl_method(rty, method, None)
                });
                if rty_raw != rty
                    && (resolved_generic.is_none()
                        || (!method_ty_args.is_empty()
                            && resolved_generic.as_ref().is_some_and(|(_, _, fd, ..)| {
                                fd.generics.len() < method_ty_args.len()
                            })))
                {
                    let raw_cand = self
                        .sema
                        .find_generic_impl_method(rty_raw, method)
                        .or_else(|| self.sema.find_trait_impl_method(rty_raw, method, None));
                    if raw_cand.is_some() {
                        resolved_generic = raw_cand;
                        resolved_rty = rty_raw;
                    }
                }
                if resolved_generic.is_none()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                {
                    let mut cur_dt = rty;
                    for _ in 0..10 {
                        let Some(raw_dt) =
                            self.sema
                                .resolve_assoc_type(cur_dt, Some(deref_tid), "Target")
                        else {
                            break;
                        };
                        let dt = self.sema.types.deref_inner(raw_dt).unwrap_or(raw_dt);
                        if dt == cur_dt {
                            break;
                        }
                        if let Some(fid) = self.sema.get_inherent_method(dt, method) {
                            let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                            for (a, &pt) in args.iter().zip(params.iter().skip(1)) {
                                if let Some(t) = self.unwrap_var_use(a, name, pt) {
                                    return Some(t);
                                }
                            }
                        }
                        resolved_generic = self
                            .sema
                            .find_generic_impl_method(dt, method)
                            .or_else(|| self.sema.find_trait_impl_method(dt, method, None));
                        if resolved_generic.is_some() {
                            resolved_rty = dt;
                            break;
                        }
                        if let TypeKind::Array { elem, .. } = *self.sema.types.get(dt) {
                            let sl = self.sema.types.intern_slice(elem);
                            resolved_generic = self.sema.find_trait_impl_method(sl, method, None);
                            if resolved_generic.is_some() {
                                resolved_rty = sl;
                                break;
                            }
                        }
                        cur_dt = dt;
                    }
                }
                if let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) =
                    resolved_generic
                {
                    let typed_params: Vec<TypeExpr> = fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { pat, ty, .. }
                                if !matches!(
                                    &pat.kind,
                                    PatKind::Ident { name: pn, .. } if pn == "self"
                                ) =>
                            {
                                Some(ty.clone())
                            }
                            _ => None,
                        })
                        .collect();
                    let mut eff_subst = imp_subst;
                    if !fdecl.generics.is_empty() {
                        for gp in &fdecl.generics {
                            match gp {
                                GenericParam::Type { name, .. } => {
                                    eff_subst.types.remove(name);
                                }
                                GenericParam::Const { name, .. } => {
                                    eff_subst.consts.remove(name);
                                }
                            }
                        }
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        self.sema.push_subst(eff_subst.clone());
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !expr_mentions_ident(a, name)
                                && let Some(at) = self.quick_infer_expr_ty(a)
                            {
                                self.sema.unify_type_expr(
                                    pte,
                                    at,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(resolved_rty),
                                );
                            } else if !expr_mentions_ident(a, name)
                                && let Some(err_ty) = self.try_err_hint
                                && let Some(res_gid) = self.sema.core_result_gid()
                                && let ExprKind::Path {
                                    segs: asegs,
                                    parent_ty_args: apta,
                                    ty_args: ata,
                                } = &a.kind
                                && apta.is_empty()
                                && ata.is_empty()
                                && asegs.last().map(String::as_str) == Some("Ok")
                                && let Some(fb) = match &pte.kind {
                                    TypeExprKind::ImplFn(fb) => Some(fb),
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1 && pargs.is_empty() => {
                                        fdecl.generics.iter().find_map(|gp| match gp {
                                            GenericParam::Type {
                                                name: gname,
                                                fn_bound: Some(fb),
                                                ..
                                            } if gname == &psegs[0] => Some(fb),
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                }
                                && fb.params.len() == 1
                                && let Some(ret_te) = fb.ret.as_deref()
                                && let Ok(ok_ty) = self.sema.resolve_type(
                                    &fb.params[0],
                                    fn_mod,
                                    Some(resolved_rty),
                                )
                                && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                                    a.span,
                                )
                            {
                                self.sema.unify_type_expr(
                                    ret_te,
                                    res_ty,
                                    &fdecl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    fn_mod,
                                    Some(resolved_rty),
                                );
                            }
                        }
                        for (wt_lhs, wt_path, wt_args) in &fdecl.where_trait_bounds {
                            if wt_path.last().map(String::as_str) == Some("Borrow")
                                && wt_args.len() == 1
                                && let GenericArg::Type(q_te) = &wt_args[0]
                                && let Ok(lhs_ty) =
                                    self.sema.resolve_type(wt_lhs, fn_mod, Some(resolved_rty))
                                && let Some(btid) = self.sema.core_trait_id("borrow", "Borrow")
                            {
                                self.sema.sync_trait_impl_index();
                                let idxs = self.sema.collect_trait_impl_candidates(btid, lhs_ty);
                                let mut uniq_q: Option<TypeId> = None;
                                let mut multi_q = false;
                                for ti_idx in idxs {
                                    let imp = &self.sema.trait_impls[ti_idx];
                                    let imp_mod = imp.mod_id;
                                    let block = alloc::rc::Rc::clone(&imp.block);
                                    if matches!(
                                        &block.target.kind,
                                        TypeExprKind::Path { segs, args }
                                            if segs.len() == 1 && args.is_empty()
                                                && block.generics.iter().any(|gp| matches!(
                                                    gp,
                                                    GenericParam::Type { name, .. } if name == &segs[0]
                                                ))
                                    ) {
                                        continue;
                                    }
                                    let Some(sub) = self.sema.match_impl_target(
                                        &block.generics,
                                        &block.target,
                                        lhs_ty,
                                        imp_mod,
                                    ) else {
                                        continue;
                                    };
                                    let Some(GenericArg::Type(bt_te)) =
                                        block.trait_path.as_ref().and_then(|(_, ta)| ta.first())
                                    else {
                                        continue;
                                    };
                                    self.sema.push_subst(sub);
                                    let resolved_q =
                                        self.sema.resolve_type(bt_te, imp_mod, Some(lhs_ty)).ok();
                                    self.sema.pop_subst();
                                    if let Some(rq) = resolved_q
                                        && rq != lhs_ty
                                    {
                                        if uniq_q.is_some_and(|u| u != rq) {
                                            multi_q = true;
                                            break;
                                        }
                                        uniq_q = Some(rq);
                                    }
                                }
                                if !multi_q && let Some(rq) = uniq_q {
                                    self.sema.unify_type_expr(
                                        q_te,
                                        rq,
                                        &fdecl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        fn_mod,
                                        Some(resolved_rty),
                                    );
                                }
                            }
                        }
                        self.sema.pop_subst();
                        for (k, v) in inf_t {
                            eff_subst.types.insert(k, v);
                        }
                        for (k, v) in inf_c {
                            eff_subst.consts.insert(k, v);
                        }
                    }
                    self.sema.push_subst(eff_subst);
                    let mut found = None;
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if !type_expr_has_infer(pte)
                            && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(resolved_rty))
                            && let Some(t) = self.unwrap_var_use(a, name, pt)
                        {
                            found = Some(t);
                            break;
                        }
                        let (pte_ref_mut, pte_inner) = match &pte.kind {
                            TypeExprKind::Ref { mutable, inner } => {
                                (Some(*mutable), inner.as_ref())
                            }
                            _ => (None, pte),
                        };
                        let skip_ambig_extend =
                            method == "extend" && self.sema.is_string_ty(resolved_rty);
                        if found.is_none()
                            && !skip_ambig_extend
                            && let TypeExprKind::ImplTrait { assoc_bounds, .. } = &pte_inner.kind
                        {
                            for (tpath, aname, ate) in assoc_bounds {
                                let tlast = tpath.last().map(String::as_str);
                                if matches!(tlast, Some("IntoIterator" | "Iterator" | "SliceLike"))
                                    && aname == "Item"
                                    && !type_expr_has_infer(ate)
                                    && let Ok(item_ty) =
                                        self.sema.resolve_type(ate, fn_mod, Some(resolved_rty))
                                    && !self.sema.types.is_unsized(item_ty)
                                {
                                    let seq_ty = if self.hint_target_gid == self.sema.core_vec_gid()
                                    {
                                        self.sema.core_vec_gid().and_then(|vgid| {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    vgid,
                                                    vec![MonoArg::Type(item_ty)],
                                                    a.span,
                                                )
                                                .ok()
                                        })
                                    } else if self.hint_target_gid == self.sema.core_option_gid() {
                                        self.sema.core_option_gid().and_then(|ogid| {
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    ogid,
                                                    vec![MonoArg::Type(item_ty)],
                                                    a.span,
                                                )
                                                .ok()
                                        })
                                    } else if self.hint_target_gid.is_none()
                                        && (tlast == Some("SliceLike")
                                            || self.hint_prefer_slice
                                            || self.hint_option_array_len.is_some())
                                    {
                                        let sl = self.sema.types.intern_slice(item_ty);
                                        if pte_ref_mut.is_none()
                                            && let ExprKind::Unary {
                                                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                                ..
                                            } = &a.kind
                                        {
                                            Some(
                                                self.sema
                                                    .types
                                                    .intern_ref(*op == UnaryOp::AddrOfMut, sl),
                                            )
                                        } else {
                                            Some(sl)
                                        }
                                    } else {
                                        None
                                    };
                                    if let Some(sty) = seq_ty {
                                        let exp_arg = match pte_ref_mut {
                                            Some(m) => self.sema.types.intern_ref(m, sty),
                                            None => sty,
                                        };
                                        if let Some(t) = self.unwrap_var_use(a, name, exp_arg) {
                                            found = Some(t);
                                            break;
                                        }
                                    }
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                        if let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte_inner.kind
                                    && psegs.len() == 1
                                    && pargs.is_empty()
                                    && let Some(GenericParam::Type {
                                        trait_bound_args,
                                        assoc_bounds,
                                        ..
                                    }) = fdecl.generics.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type { name: gn, .. } if gn == &psegs[0])
                                    })
                                {
                                    let p_name = &psegs[0];
                                    for (tpath, aname, ate) in (!skip_ambig_extend)
                                        .then(|| {
                                            assoc_bounds
                                                .iter()
                                                .map(|(tp, an, at)| (tp, an, at))
                                                .chain(fdecl.where_assoc_bounds.iter().filter_map(
                                                    |(lhs_te, tp, an, at)| {
                                                        matches!(
                                                            &lhs_te.kind,
                                                            TypeExprKind::Path { segs, args }
                                                                if segs.len() == 1
                                                                    && args.is_empty()
                                                                    && &segs[0] == p_name
                                                        )
                                                        .then_some((tp, an, at))
                                                    },
                                                ))
                                        })
                                        .into_iter()
                                        .flatten()
                                    {
                                        let tlast = tpath.last().map(String::as_str);
                                        if matches!(
                                            tlast,
                                            Some("IntoIterator" | "Iterator" | "SliceLike")
                                        ) && aname == "Item"
                                            && !type_expr_has_infer(ate)
                                            && let Ok(item_ty) = self.sema.resolve_type(
                                                ate,
                                                fn_mod,
                                                Some(resolved_rty),
                                            )
                                            && !self.sema.types.is_unsized(item_ty)
                                        {
                                            let seq_ty = if self.hint_target_gid
                                                == self.sema.core_vec_gid()
                                            {
                                                self.sema.core_vec_gid().and_then(|vgid| {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            vgid,
                                                            vec![MonoArg::Type(item_ty)],
                                                            a.span,
                                                        )
                                                        .ok()
                                                })
                                            } else if self.hint_target_gid
                                                == self.sema.core_option_gid()
                                            {
                                                self.sema.core_option_gid().and_then(|ogid| {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            ogid,
                                                            vec![MonoArg::Type(item_ty)],
                                                            a.span,
                                                        )
                                                        .ok()
                                                })
                                            } else if self.hint_target_gid.is_none()
                                                && (tlast == Some("SliceLike")
                                                    || self.hint_prefer_slice
                                                    || self.hint_option_array_len.is_some())
                                            {
                                                let sl = self.sema.types.intern_slice(item_ty);
                                                if pte_ref_mut.is_none()
                                                    && let ExprKind::Unary {
                                                        op:
                                                            op @ (UnaryOp::AddrOf
                                                            | UnaryOp::AddrOfMut),
                                                        ..
                                                    } = &a.kind
                                                {
                                                    Some(
                                                        self.sema.types.intern_ref(
                                                            *op == UnaryOp::AddrOfMut,
                                                            sl,
                                                        ),
                                                    )
                                                } else {
                                                    Some(sl)
                                                }
                                            } else {
                                                None
                                            };
                                            if let Some(sty) = seq_ty {
                                                let exp_arg = match pte_ref_mut {
                                                    Some(m) => self.sema.types.intern_ref(m, sty),
                                                    None => sty,
                                                };
                                                if let Some(t) =
                                                    self.unwrap_var_use(a, name, exp_arg)
                                                {
                                                    found = Some(t);
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if found.is_some() {
                                        break;
                                    }
                                    for (tpath, targs) in trait_bound_args {
                                        let tlast = tpath.last().map(String::as_str);
                                        if matches!(
                                            tlast,
                                            Some("AsRef" | "RangeBounds" | "Extend" | "Into")
                                        )
                                            && let Some(GenericArg::Type(target_te)) = targs.first()
                                            && !type_expr_has_infer(target_te)
                                            && let Ok(target_ty) =
                                                self.sema.resolve_type(target_te, fn_mod, Some(resolved_rty))
                                        {
                                            let found_t = if tlast == Some("Into") {
                                                if pte_ref_mut.is_none()
                                                    && !self.sema.types.is_unsized(target_ty)
                                                    && !matches!(
                                                        self.sema.types.get(target_ty),
                                                        TypeKind::DynTrait(_)
                                                    )
                                                    && (self.sema.types.is_numeric(target_ty)
                                                        || self.hint_target_gid.is_some_and(|g| {
                                                            let eff_g =
                                                                self.unwrap_generic_type_alias(g);
                                                            self.sema
                                                                .mono_type_origin
                                                                .get(&target_ty)
                                                                .is_some_and(|(og, _)| {
                                                                    self.unwrap_generic_type_alias(
                                                                        *og,
                                                                    ) == eff_g
                                                                })
                                                                && !self.has_cross_inst_from_impl(
                                                                    eff_g, target_ty,
                                                                )
                                                        }))
                                                {
                                                    self.unwrap_var_use(a, name, target_ty)
                                                } else {
                                                    None
                                                }
                                            } else if tlast == Some("Extend") {
                                                if self.hint_target_gid == self.sema.core_vec_gid()
                                                    && let Some(vgid) = self.sema.core_vec_gid()
                                                    && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                                        vgid,
                                                        vec![MonoArg::Type(target_ty)],
                                                        a.span,
                                                    )
                                                {
                                                    let exp_arg = match pte_ref_mut {
                                                        Some(m) => self.sema.types.intern_ref(m, vty),
                                                        None => vty,
                                                    };
                                                    self.unwrap_var_use(a, name, exp_arg)
                                                } else {
                                                    None
                                                }
                                            } else if tlast == Some("AsRef") {
                                                let ref_t =
                                                    self.sema.types.intern_ref(false, target_ty);
                                                self.unwrap_var_use(a, name, ref_t)
                                                    .or_else(|| self.unwrap_var_use(a, name, target_ty))
                                            } else {
                                                self.unwrap_var_use(a, name, target_ty)
                                            };
                                            if let Some(t) = found_t {
                                                found = Some(t);
                                                break;
                                            }
                                        } else if (if pte_ref_mut.is_none() {
                                            is_var_path(a, name)
                                        } else {
                                            matches!(
                                                &a.kind,
                                                ExprKind::Unary {
                                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                    expr,
                                                } if is_var_path(expr, name)
                                            )
                                        })
                                            && let Some(tgid) = self.hint_target_gid
                                            && let eff_tgid = self.unwrap_generic_type_alias(tgid)
                                            && let Some(GenericArg::Type(target_te)) = targs.first()
                                            && !type_expr_has_infer(target_te)
                                            && let Ok(target_ty) = self.sema.resolve_type(
                                                target_te,
                                                fn_mod,
                                                Some(resolved_rty),
                                            )
                                            && let Some(btid) =
                                                self.sema.resolve_trait_path(tpath, fn_mod)
                                        {
                                            self.sema.sync_trait_impl_index();
                                            let cand_idxs = self
                                                .sema
                                                .trait_impls_by_trait
                                                .get(&btid)
                                                .cloned()
                                                .unwrap_or_default();
                                            for ti_idx in cand_idxs {
                                                let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                                    let imp = &self.sema.trait_impls[ti_idx];
                                                    let Some((_, ref ta)) = imp.block.trait_path
                                                    else {
                                                        continue;
                                                    };
                                                    (
                                                        imp.mod_id,
                                                        imp.block.generics.clone(),
                                                        imp.block.target.clone(),
                                                        ta.clone(),
                                                    )
                                                };
                                                let TypeExprKind::Path { segs: tsegs, .. } =
                                                    &imp_target.kind
                                                else {
                                                    continue;
                                                };
                                                let Some(igid) = self
                                                    .sema
                                                    .resolve_generic_type_path(tsegs, imp_mod)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                                else {
                                                    continue;
                                                };
                                                if igid != eff_tgid {
                                                    continue;
                                                }
                                                let Some(GenericArg::Type(imp_ta0)) =
                                                    imp_targs.first()
                                                else {
                                                    continue;
                                                };
                                                let mut inf_t2 = BTreeMap::new();
                                                let mut inf_c2 = BTreeMap::new();
                                                self.sema.unify_type_expr(
                                                    imp_ta0,
                                                    target_ty,
                                                    &imp_gens,
                                                    &mut inf_t2,
                                                    &mut inf_c2,
                                                    imp_mod,
                                                    None,
                                                );
                                                if (!inf_t2.is_empty() || !inf_c2.is_empty())
                                                    && let Some(inst) = self.try_resolve_under(
                                                        &imp_target,
                                                        imp_mod,
                                                        None,
                                                        None,
                                                        &inf_t2,
                                                        &inf_c2,
                                                    )
                                                {
                                                    found = Some(inst);
                                                    break;
                                                }
                                            }
                                            if found.is_some() {
                                                break;
                                            }
                                        }
                                    }
                                    if found.is_some() {
                                        break;
                                    }
                                }
                        if found.is_none()
                            && let TypeExprKind::Path {
                                segs: opt_segs,
                                args: opt_args,
                            } = &pte_inner.kind
                            && opt_segs.last().map(String::as_str) == Some("Option")
                            && opt_args.len() == 1
                            && let GenericArg::Type(inner_te) = &opt_args[0]
                            && let Some(opt_gid) = self.sema.core_option_gid()
                        {
                            let bound_specs: Vec<(Vec<String>, Vec<GenericArg>)> = match &inner_te
                                .kind
                            {
                                TypeExprKind::ImplTrait { bound_args, .. } => bound_args.clone(),
                                TypeExprKind::Path { segs: ps, args: pa }
                                    if ps.len() == 1 && pa.is_empty() =>
                                {
                                    fdecl
                                        .generics
                                        .iter()
                                        .find_map(|gp| match gp {
                                            GenericParam::Type {
                                                name: gn,
                                                trait_bound_args,
                                                ..
                                            } if gn == &ps[0] => Some(trait_bound_args.clone()),
                                            _ => None,
                                        })
                                        .unwrap_or_default()
                                }
                                _ => Vec::new(),
                            };
                            for (bt_path, bt_args) in &bound_specs {
                                let Some(btid) = self.sema.resolve_trait_path(bt_path, fn_mod)
                                else {
                                    continue;
                                };
                                let btr = self.sema.traits[btid.0 as usize].clone();
                                let mut tsubst = SubstEnv::default();
                                for (gp, ga) in btr.decl.generics.iter().zip(bt_args.iter()) {
                                    if let (
                                        GenericParam::Type { name: gn, .. },
                                        GenericArg::Type(ate),
                                    ) = (gp, ga)
                                        && let Ok(at) =
                                            self.sema.resolve_type(ate, fn_mod, Some(resolved_rty))
                                    {
                                        tsubst.types.insert(gn.clone(), at);
                                    }
                                }
                                let saved_ts = core::mem::take(&mut self.sema.subst_stack);
                                self.sema.push_subst(tsubst);
                                let mut into_target = None;
                                for (sp, sargs) in &btr.decl.supertrait_bound_args {
                                    if sp.last().map(String::as_str) == Some("Into")
                                        && let Some(GenericArg::Type(tgt_te)) = sargs.first()
                                        && let Ok(tgt_ty) =
                                            self.sema.resolve_type(tgt_te, btr.mod_id, None)
                                    {
                                        into_target = Some(tgt_ty);
                                        break;
                                    }
                                }
                                self.sema.subst_stack = saved_ts;
                                if let Some(tgt_ty) = into_target
                                    && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(tgt_ty)],
                                        a.span,
                                    )
                                    && let Some(t) = self.unwrap_var_use(a, name, opt_ty)
                                {
                                    found = Some(t);
                                    break;
                                }
                            }
                            if found.is_some() {
                                break;
                            }
                        }
                    }
                    let mut closure_scans: Vec<(Vec<(Pat, TypeId)>, &Expr)> = Vec::new();
                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                        if let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &a.kind
                            && !cparams.iter().any(|p| pat_binds_name(&p.pat, name))
                        {
                            let fb_opt = match &pte.kind {
                                TypeExprKind::ImplFn(fb) => Some(fb),
                                TypeExprKind::Path { segs, args: pa }
                                    if segs.len() == 1 && pa.is_empty() =>
                                {
                                    fdecl.generics.iter().find_map(|gp| match gp {
                                        GenericParam::Type {
                                            name: gn,
                                            fn_bound: Some(fb),
                                            ..
                                        } if gn == &segs[0] => Some(fb),
                                        _ => None,
                                    })
                                }
                                _ => None,
                            };
                            if let Some(fb) = fb_opt
                                && fb.params.len() == cparams.len()
                            {
                                let mut bound_ps = Vec::new();
                                for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                                    if !type_expr_has_infer(fbp)
                                        && let Ok(pty) =
                                            self.sema.resolve_type(fbp, fn_mod, Some(resolved_rty))
                                    {
                                        bound_ps.push((cp.pat.clone(), pty));
                                    }
                                }
                                if !bound_ps.is_empty() {
                                    closure_scans.push((bound_ps, cbody.as_ref()));
                                }
                            }
                        }
                    }
                    self.sema.pop_subst();
                    if found.is_some() {
                        return found;
                    }
                    for (bound_ps, cbody) in closure_scans {
                        let mark = self.hint_env.len();
                        for (cpat, pty) in &bound_ps {
                            self.push_pat_hint_bindings(cpat, *pty, name);
                        }
                        let saved_inf_ret = self.is_inferring_ret;
                        self.is_inferring_ret = true;
                        let res = self.scan_expr_for_var_hint(name, cbody);
                        self.is_inferring_ret = saved_inf_ret;
                        self.hint_env.truncate(mark);
                        if res.is_some() {
                            return res;
                        }
                    }
                }
            }
        } else if !args.is_empty() {
            let arg_mentions_var = |a: &Expr| -> bool {
                let inner = match &a.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr,
                    } => expr.as_ref(),
                    _ => a,
                };
                is_var_path(inner, name)
                    || matches!(
                        &inner.kind,
                        ExprKind::Index { base, .. } if is_var_path(base, name)
                    )
            };
            if let Some((arg_idx, target_arg)) =
                args.iter().enumerate().find(|(_, a)| arg_mentions_var(a))
            {
                self.sema.sync_generic_impl_index();
                let has_inherent =
                    self.sema
                        .inherent_methods_by_name
                        .get(method)
                        .is_some_and(|list| {
                            list.iter().any(|&(_, fid)| {
                                let sig = &self.sema.fn_sigs[fid.0 as usize];
                                sig.self_param.is_some() && sig.params.len() == args.len() + 1
                            })
                        })
                        || self
                            .sema
                            .generic_impl_method_index
                            .get(method)
                            .is_some_and(|cands| {
                                cands.iter().any(|&(gi, ii)| {
                                    matches!(
                                        &self.sema.generic_impls[gi].block.items[ii].kind,
                                        ItemKind::Fn(m)
                                            if matches!(
                                                m.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            ) && m.params.len() == args.len() + 1
                                    )
                                })
                            });
                let mut uniq_pt: Option<TypeId> = None;
                let mut conflict = has_inherent;
                self.sema.sync_traits_method_index();
                let trait_cands: Vec<(usize, usize)> = if conflict {
                    Vec::new()
                } else {
                    self.sema
                        .traits_by_method_name
                        .get(method)
                        .cloned()
                        .unwrap_or_default()
                };
                for (ti, ii) in trait_cands {
                    let td = &self.sema.traits[ti];
                    let tid = TraitId(ti as u32);
                    let in_scope = td.mod_id == self.mod_id
                        || self.sema.modules[self.mod_id]
                            .traits
                            .values()
                            .any(|&t| t == tid);
                    if !in_scope {
                        continue;
                    }
                    let tmod = td.mod_id;
                    let info_opt = match &self.sema.traits[ti].decl.items[ii] {
                        TraitItem::Fn(m)
                            if matches!(m.params.first(), Some(FnParam::SelfParam { .. })) =>
                        {
                            let typed: Vec<&TypeExpr> = m
                                .params
                                .iter()
                                .skip(1)
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            if typed.len() == args.len() {
                                Some((typed[arg_idx].clone(), m.generics.clone()))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    let Some((pte, mgens)) = info_opt else {
                        continue;
                    };
                    if type_expr_has_infer(&pte) {
                        conflict = true;
                        break;
                    }
                    let resolved_pt = self.sema.resolve_type(&pte, tmod, None).ok().or_else(|| {
                        if let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                            && psegs.len() == 1
                            && pargs.is_empty()
                            && let Some(GenericParam::Type {
                                trait_bound_args, ..
                            }) = mgens.iter().find(|gp| {
                                matches!(gp, GenericParam::Type { name: gn, .. } if gn == &psegs[0])
                            })
                        {
                            for (tpath, targs) in trait_bound_args {
                                if tpath.last().map(String::as_str) == Some("AsRef")
                                    && let Some(GenericArg::Type(target_te)) = targs.first()
                                    && !type_expr_has_infer(target_te)
                                    && let Ok(target_ty) =
                                        self.sema.resolve_type(target_te, tmod, None)
                                {
                                    return Some(self.sema.types.intern_ref(false, target_ty));
                                }
                            }
                        }
                        None
                    });
                    let Some(pt) = resolved_pt else {
                        conflict = true;
                        break;
                    };
                    if let Some(prev) = uniq_pt {
                        if prev != pt {
                            conflict = true;
                            break;
                        }
                    } else {
                        uniq_pt = Some(pt);
                    }
                }
                if !conflict
                    && let Some(pt) = uniq_pt
                    && let Some(t) = self.unwrap_var_use(target_arg, name, pt)
                {
                    return Some(t);
                }
            }
        }
        if !args.is_empty()
            && is_var_path(&args[0], name)
            && matches!(
                method.as_str(),
                "reserve"
                    | "reserve_exact"
                    | "try_reserve"
                    | "try_reserve_exact"
                    | "resize"
                    | "truncate"
                    | "split_off"
            )
        {
            return Some(TY_USIZE);
        }
        // Infer a range endpoint variable from a downstream iterator closure
        // (e.g. `let n = ...; (0..n).map(|k| byte(a, ra + k, sa)).sum()`).
        {
            let mut root = receiver;
            while let ExprKind::MethodCall {
                receiver: r,
                method: m,
                ..
            } = &root.kind
                && matches!(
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
                )
            {
                root = r;
            }
            if let ExprKind::Range { start, end, .. } = &root.kind {
                let (c_arg, pidx, by_ref) = match method.as_str() {
                    "map" | "flat_map" | "filter_map" | "for_each" | "any" | "all" | "find_map"
                    | "position" | "try_for_each" => (args.first(), 0usize, false),
                    "filter" | "find" | "inspect" | "min_by_key" | "max_by_key" => {
                        (args.first(), 0usize, true)
                    }
                    "fold" | "try_fold" => (args.get(1), 1usize, false),
                    _ => (None, 0usize, false),
                };
                if let Some(Expr {
                    kind: ExprKind::Closure { params, body, .. },
                    ..
                }) = c_arg
                    && let Some(cp) = params.get(pidx)
                {
                    let pat_info = match &cp.pat.kind {
                        PatKind::Ident {
                            name: pn,
                            subpat: None,
                            ..
                        } => Some((pn.as_str(), false)),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name: pn,
                                subpat: None,
                                ..
                            } => Some((pn.as_str(), true)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((pname, peeled_pat_ref)) = pat_info
                        && pname != name
                        && let Some(raw) = self.scan_expr_for_var_hint(pname, body)
                    {
                        let elem = if by_ref && !peeled_pat_ref {
                            self.sema.types.deref_inner(raw).unwrap_or(raw)
                        } else {
                            raw
                        };
                        if !self.sema.types.is_unsized(elem) {
                            if let Some(s) = start.as_deref()
                                && let Some(t) = self.unwrap_var_use(s, name, elem)
                            {
                                return Some(t);
                            }
                            if let Some(e) = end.as_deref()
                                && let Some(t) = self.unwrap_var_use(e, name, elem)
                            {
                                return Some(t);
                            }
                        }
                    }
                }
            }
        }
        let recv_ty_for_cb = self.quick_infer_expr_ty(receiver);
        for (ai, a) in args.iter().enumerate() {
            if let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &a.kind
            {
                if cparams.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                    continue;
                }
                let mark = self.hint_env.len();
                let mut pushed = false;
                if let Some(rty) = recv_ty_for_cb
                    && let Some((c_ps, _)) = self.method_param_closure_hint(rty, method, ai)
                {
                    for (cp, &pt) in cparams.iter().zip(c_ps.iter()) {
                        self.push_pat_hint_bindings(&cp.pat, pt, name);
                    }
                    pushed = true;
                }
                if !pushed {
                    for cp in cparams {
                        if let Some(te) = &cp.ty
                            && !type_expr_has_infer(te)
                            && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        {
                            self.push_pat_hint_bindings(&cp.pat, pt, name);
                        }
                    }
                }
                let res = self.scan_expr_for_var_hint(name, cbody);
                self.hint_env.truncate(mark);
                if let Some(t) = res {
                    return Some(t);
                }
                continue;
            }
            if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                return Some(t);
            }
        }
        let recv_is_var_or_slice = is_var_path(receiver, name)
            || matches!(
                &receiver.kind,
                ExprKind::Index { base, index }
                    if is_var_path(base, name)
                        && matches!(index.kind, ExprKind::Range { .. })
            );
        if recv_is_var_or_slice && args.len() == 1 {
            if matches!(
                method.as_str(),
                "copy_from_slice" | "clone_from_slice" | "swap_with_slice"
            ) && let Some(at) = self.quick_infer_expr_ty(&args[0])
            {
                let inner = self.sema.types.deref_inner(at).unwrap_or(at);
                let elem = match self.sema.types.get(inner) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => self.sema.vec_elem_ty(inner),
                };
                if let Some(et) = elem {
                    return Some(self.sema.types.intern_slice(et));
                }
            } else if method == "fill"
                && let Some(et) = self.quick_infer_expr_ty(&args[0])
            {
                return Some(self.sema.types.intern_slice(et));
            } else if method == "contains"
                && is_var_path(receiver, name)
                && let Some(rgid) = self.hint_target_gid
                && matches!(
                    self.sema.generic_types[rgid.0 as usize].name.as_str(),
                    "Range" | "RangeInclusive" | "RangeFrom" | "RangeTo" | "RangeToInclusive"
                )
                && let Some(at) = self.quick_infer_expr_ty(&args[0])
            {
                let elem = self.sema.types.deref_inner(at).unwrap_or(at);
                if !self.sema.types.is_unsized(elem)
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return Some(rt);
                }
            }
        }
        if is_var_path(receiver, name)
            && let Some(opt_gid) = self.hint_target_gid
            && Some(opt_gid) == self.sema.core_option_gid()
        {
            let (c_arg, by_ref) = match method.as_str() {
                "and_then" | "map" | "is_some_and" => (args.first(), false),
                "filter" | "inspect" => (args.first(), true),
                "map_or" | "map_or_else" => (args.get(1), false),
                _ => (None, false),
            };
            if let Some(Expr {
                kind: ExprKind::Closure { params, body, .. },
                ..
            }) = c_arg
                && params.len() == 1
            {
                let pat_info = match &params[0].pat.kind {
                    PatKind::Ident {
                        name: pn,
                        subpat: None,
                        ..
                    } => Some((pn.as_str(), false)),
                    PatKind::Ref { inner, .. } => match &inner.kind {
                        PatKind::Ident {
                            name: pn,
                            subpat: None,
                            ..
                        } => Some((pn.as_str(), true)),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some((pname, peeled_pat_ref)) = pat_info
                    && pname != name
                    && let Some(raw) = self.scan_expr_for_var_hint(pname, body)
                {
                    let inner = if by_ref && !peeled_pat_ref {
                        self.sema.types.deref_inner(raw).unwrap_or(raw)
                    } else {
                        raw
                    };
                    if !self.sema.types.is_unsized(inner)
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                }
            }
        }
        if is_var_path(receiver, name) {
            // Infer generic builder receiver type from a method taking a closure whose
            // return type binds the builder's type parameter (e.g. `builder.add(|_| Dev::new())`).
            if let Some(tgid) = self.hint_target_gid
                && !args.is_empty()
                && args
                    .iter()
                    .any(|a| matches!(a.kind, ExprKind::Closure { .. }))
            {
                self.sema.sync_generic_impl_index();
                let cand_gis: Vec<(usize, usize)> = self
                    .sema
                    .generic_impl_by_gid_method
                    .get(&(tgid, method.clone()))
                    .cloned()
                    .unwrap_or_default();
                for (gi, ii) in cand_gis {
                    let imp = self.sema.generic_impls[gi].clone();
                    let ItemKind::Fn(m_fdecl) = &imp.block.items[ii].kind else {
                        continue;
                    };
                    if imp.block.generics.is_empty()
                        || !matches!(m_fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        continue;
                    }
                    let typed_ps: Vec<&TypeExpr> = m_fdecl
                        .params
                        .iter()
                        .filter_map(|p| match p {
                            FnParam::Typed { ty, .. } => Some(ty),
                            _ => None,
                        })
                        .collect();
                    if typed_ps.len() != args.len() {
                        continue;
                    }
                    let mut m_all_gens = imp.block.generics.clone();
                    m_all_gens.extend(m_fdecl.generics.iter().cloned());
                    let mut m_inf_t = BTreeMap::new();
                    let mut m_inf_c = BTreeMap::new();
                    for (a, pte) in args.iter().zip(typed_ps.iter()) {
                        let ExprKind::Closure { body, .. } = &a.kind else {
                            continue;
                        };
                        let fn_ret_te = match &pte.kind {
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
                        let Some(fb_ret_te) = fn_ret_te else {
                            continue;
                        };
                        let cbody_ty = match &body.kind {
                            ExprKind::Block { block, .. } => {
                                let mark = self.hint_env.len();
                                for st in &block.stmts {
                                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                        let bty = ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| {
                                                init.as_ref()
                                                    .and_then(|ie| self.quick_infer_expr_ty(ie))
                                            });
                                        if let Some(bt) = bty {
                                            self.push_pat_hint_bindings(pat, bt, "");
                                        }
                                    }
                                }
                                let res = block
                                    .tail
                                    .as_deref()
                                    .and_then(|t| self.quick_infer_expr_ty(t));
                                self.hint_env.truncate(mark);
                                res
                            }
                            _ => self.quick_infer_expr_ty(body),
                        };
                        if let Some(cty) = cbody_ty {
                            self.sema.unify_type_expr(
                                fb_ret_te,
                                cty,
                                &m_all_gens,
                                &mut m_inf_t,
                                &mut m_inf_c,
                                imp.mod_id,
                                None,
                            );
                        }
                    }
                    if (!m_inf_t.is_empty() || !m_inf_c.is_empty())
                        && let Some(recv_ty) = self.try_resolve_under(
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            None,
                            &m_inf_t,
                            &m_inf_c,
                        )
                    {
                        return Some(recv_ty);
                    }
                }
            }
            let is_builtin_common = matches!(
                method.as_str(),
                "parse"
                    | "len"
                    | "is_empty"
                    | "trim"
                    | "trim_start"
                    | "trim_end"
                    | "split"
                    | "rsplit"
                    | "split_once"
                    | "rsplit_once"
                    | "splitn"
                    | "rsplitn"
                    | "split_inclusive"
                    | "split_terminator"
                    | "rsplit_terminator"
                    | "starts_with"
                    | "ends_with"
                    | "strip_prefix"
                    | "strip_suffix"
                    | "contains"
                    | "find"
                    | "rfind"
                    | "replace"
                    | "repeat"
                    | "get"
                    | "get_mut"
                    | "iter"
                    | "iter_mut"
                    | "into_iter"
                    | "chars"
                    | "bytes"
                    | "as_bytes"
                    | "as_str"
                    | "as_slice"
                    | "to_string"
                    | "to_owned"
                    | "to_vec"
                    | "to_ascii_lowercase"
                    | "to_ascii_uppercase"
                    | "clone"
                    | "copied"
                    | "cloned"
                    | "into"
                    | "from"
                    | "map"
                    | "filter"
                    | "collect"
                    | "push"
                    | "pop"
                    | "insert"
                    | "remove"
                    | "clear"
                    | "first"
                    | "last"
            );
            if !is_builtin_common {
                self.sema.sync_generic_impl_index();
                self.sema.sync_traits_method_index();
                let mut uniq: Option<TypeId> = None;
                let mut multi =
                    self.sema
                        .generic_impl_method_index
                        .get(method)
                        .is_some_and(|cands| {
                            cands.iter().any(|&(gi, ii)| {
                                matches!(
                                    &self.sema.generic_impls[gi].block.items[ii].kind,
                                    ItemKind::Fn(m)
                                        if matches!(
                                            m.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                )
                            })
                        })
                        || self
                            .sema
                            .traits_by_method_name
                            .get(method)
                            .is_some_and(|cands| {
                                cands.iter().any(|&(ti, ii)| {
                                    matches!(
                                        &self.sema.traits[ti].decl.items[ii],
                                        TraitItem::Fn(m)
                                            if matches!(
                                                m.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            )
                                    )
                                })
                            });
                if !multi && let Some(list) = self.sema.inherent_methods_by_name.get(method) {
                    for &(ity, fid) in list {
                        let sig = &self.sema.fn_sigs[fid.0 as usize];
                        if sig.self_param.is_some() && sig.params.len() == args.len() + 1 {
                            if uniq.is_some() {
                                multi = true;
                                break;
                            }
                            uniq = Some(ity);
                        }
                    }
                }
                if !multi && let Some(ity) = uniq {
                    return Some(ity);
                }
            }
            // Generic impl method whose first argument has type `Self` or `&Self`
            // (e.g. `s1.carrying_add(&Uint::select(&Uint::ZERO, &l0, ...), Limb::ZERO)`).
            if !is_builtin_common
                && !args.is_empty()
                && let Some(a0_ty) = self.quick_infer_expr_ty(&args[0])
            {
                let a0_inner = self.sema.types.deref_inner(a0_ty).unwrap_or(a0_ty);
                if matches!(
                    self.sema.types.get(a0_inner),
                    TypeKind::Struct(_) | TypeKind::Enum(_)
                ) && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                    self.sema.find_generic_impl_method(a0_inner, method)
                    && fdecl.params.len() == args.len() + 1
                    && let Some(FnParam::Typed { ty: p1_te, .. }) = fdecl.params.get(1)
                    && let Some(p1_ty) = self.try_resolve_under(
                        p1_te,
                        imp_mod,
                        Some(a0_inner),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                    )
                    && (p1_ty == a0_ty || self.sema.types.deref_inner(p1_ty) == Some(a0_inner))
                {
                    return Some(a0_inner);
                }
            }
            // Unique in-scope generic trait method on a `&dyn Trait<...>` receiver
            // (e.g. `resolver.dyn_resolve(self, resource, input).await`).
            if !is_builtin_common && self.hint_target_gid.is_none() {
                self.sema.sync_generic_impl_index();
                let has_inherent = self
                    .sema
                    .inherent_methods_by_name
                    .get(method)
                    .is_some_and(|v| !v.is_empty())
                    || self
                        .sema
                        .generic_impl_method_index
                        .get(method)
                        .is_some_and(|cands| {
                            cands.iter().any(|&(gi, ii)| {
                                matches!(
                                    &self.sema.generic_impls[gi].block.items[ii].kind,
                                    ItemKind::Fn(m)
                                        if matches!(
                                            m.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                )
                            })
                        });
                let mut cand_trait: Option<(TraitId, FnDecl, usize)> = None;
                let mut multi_trait = has_inherent;
                if !multi_trait {
                    self.sema.sync_traits_method_index();
                    let t_cands: Vec<(usize, usize)> = self
                        .sema
                        .traits_by_method_name
                        .get(method)
                        .cloned()
                        .unwrap_or_default();
                    for (ti, ii) in t_cands {
                        let td = &self.sema.traits[ti];
                        if td.decl.generics.is_empty() {
                            continue;
                        }
                        let tid = TraitId(ti as u32);
                        let in_scope = td.mod_id == self.mod_id
                            || self.sema.modules[self.mod_id]
                                .traits
                                .values()
                                .any(|&t| t == tid);
                        if !in_scope {
                            continue;
                        }
                        if let TraitItem::Fn(dm) = &td.decl.items[ii]
                            && dm.params.len() == args.len() + 1
                            && dm.generics.is_empty()
                            && matches!(
                                dm.params.first(),
                                Some(FnParam::SelfParam { is_ref: true, .. })
                            )
                        {
                            if cand_trait.is_some() {
                                multi_trait = true;
                                break;
                            }
                            cand_trait = Some((tid, dm.clone(), td.mod_id));
                        }
                    }
                }
                if !multi_trait && let Some((tid, dm, tmod)) = cand_trait {
                    let (tname, tgens) = {
                        let tr = &self.sema.traits[tid.0 as usize];
                        (tr.decl.name.clone(), tr.decl.generics.clone())
                    };
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (p, a) in dm.params.iter().skip(1).zip(args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(at) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte, at, &tgens, &mut inf_t, &mut inf_c, tmod, None,
                            );
                        }
                    }
                    if !self.is_inferring_ret
                        && let Some(ref ret_te) = dm.ret
                    {
                        fn extract_async_output(te: &TypeExpr) -> &TypeExpr {
                            if let TypeExprKind::Path { segs, args } = &te.kind
                                && matches!(segs.last().map(String::as_str), Some("Pin" | "Box"))
                                && let Some(GenericArg::Type(inner)) = args.first()
                            {
                                return extract_async_output(inner);
                            }
                            if let TypeExprKind::DynTrait { assoc_bindings, .. } = &te.kind
                                && let Some((_, out_te)) =
                                    assoc_bindings.iter().find(|(k, _)| k == "Output")
                            {
                                return out_te;
                            }
                            te
                        }
                        let out_te = extract_async_output(ret_te);
                        self.sema.unify_type_expr(
                            out_te,
                            self.ret_ty,
                            &tgens,
                            &mut inf_t,
                            &mut inf_c,
                            tmod,
                            None,
                        );
                    }
                    let mut dt_args = Vec::new();
                    let mut all_ok = true;
                    for gp in &tgens {
                        if let GenericParam::Type { name: gname, .. } = gp {
                            if let Some(&t) = inf_t.get(gname) {
                                dt_args.push(t);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                    }
                    if all_ok {
                        let dyn_ty = self.sema.types.intern_dyn_trait(DynTraitType {
                            trait_id: tid.0 as usize,
                            name: tname,
                            type_args: dt_args,
                            assoc_bindings: Vec::new(),
                            fn_sig: None,
                        });
                        return Some(self.sema.types.intern_ref(false, dyn_ty));
                    }
                }
            }
        }
        self.scan_expr_for_var_hint(name, receiver)
    }

    pub(super) fn expr_has_unbound_generic_ret(&mut self, expr: &Expr) -> bool {
        fn fn_has_unbound_ret(fdecl: &FnDecl) -> bool {
            if fdecl.generics.is_empty() {
                return false;
            }
            let Some(ret_te) = &fdecl.ret else {
                return false;
            };
            fdecl.generics.iter().any(|gp| match gp {
                GenericParam::Type { name, .. } | GenericParam::Const { name, .. } => {
                    type_expr_mentions_ident(ret_te, name)
                        && !fdecl.params.iter().any(|p| match p {
                            FnParam::Typed { ty, .. } => {
                                type_expr_mentions_ident_directly(ty, name)
                            }
                            FnParam::SelfParam { .. } => false,
                        })
                        && !fdecl.generics.iter().any(|other| match other {
                            GenericParam::Type {
                                fn_bound,
                                trait_bound_args,
                                assoc_bounds,
                                ..
                            } => {
                                fn_bound.as_ref().is_some_and(|fb| {
                                    fb.params
                                        .iter()
                                        .any(|pt| type_expr_mentions_ident(pt, name))
                                        || fb
                                            .ret
                                            .as_deref()
                                            .is_some_and(|rt| type_expr_mentions_ident(rt, name))
                                }) || trait_bound_args.iter().any(|(bp, args)| {
                                    !matches!(
                                        bp.last().map(String::as_str),
                                        Some(
                                            "Upcast"
                                                | "Into"
                                                | "TryInto"
                                                | "AsRef"
                                                | "AsMut"
                                                | "Borrow"
                                                | "BorrowMut"
                                        )
                                    ) && args.iter().any(|ga| match ga {
                                        GenericArg::Type(t) => type_expr_mentions_ident(t, name),
                                        _ => false,
                                    })
                                }) || assoc_bounds
                                    .iter()
                                    .any(|(_, _, ate)| type_expr_mentions_ident(ate, name))
                            }
                            _ => false,
                        })
                }
            })
        }
        fn type_expr_has_infer(te: &TypeExpr) -> bool {
            match &te.kind {
                TypeExprKind::Infer => true,
                TypeExprKind::Path { args, .. } => args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_has_infer(t),
                    _ => false,
                }),
                TypeExprKind::Ref { inner, .. }
                | TypeExprKind::Ptr { inner, .. }
                | TypeExprKind::Slice(inner)
                | TypeExprKind::Array(inner, _) => type_expr_has_infer(inner),
                TypeExprKind::Tuple(es) => es.iter().any(type_expr_has_infer),
                TypeExprKind::DynTrait {
                    args,
                    assoc_bindings,
                    fn_bound,
                    ..
                } => {
                    args.iter().any(|ga| match ga {
                        GenericArg::Type(t) => type_expr_has_infer(t),
                        _ => false,
                    }) || assoc_bindings.iter().any(|(_, t)| type_expr_has_infer(t))
                        || fn_bound.as_ref().is_some_and(|fb| {
                            fb.params.iter().any(type_expr_has_infer)
                                || fb.ret.as_deref().is_some_and(type_expr_has_infer)
                        })
                }
                _ => false,
            }
        }
        fn args_missing_or_infer(args: &[GenericArg]) -> bool {
            args.is_empty()
                || args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_has_infer(t),
                    _ => false,
                })
        }
        match &expr.kind {
            ExprKind::Try(inner)
            | ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                expr: inner,
            }
            | ExprKind::ArrayRepeat { value: inner, .. }
            | ExprKind::Field { base: inner, .. } => self.expr_has_unbound_generic_ret(inner),
            ExprKind::Tuple(es) => es.iter().any(|e| self.expr_has_unbound_generic_ret(e)),
            ExprKind::Match { scrutinee, arms } => {
                if self.expr_has_unbound_generic_ret(scrutinee) {
                    return true;
                }
                let is_concrete_ctor = |this: &mut Self, body: &Expr, vname: &str| {
                    if let ExprKind::Call { callee, args } = &body.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs.last().map(String::as_str) == Some(vname)
                    {
                        !super::expr_needs_inference_hint(&args[0])
                            && !this.expr_has_unbound_generic_ret(&args[0])
                    } else {
                        false
                    }
                };
                let has_concrete_some =
                    arms.iter().any(|a| is_concrete_ctor(self, &a.body, "Some"));
                let has_concrete_ok_and_err =
                    arms.iter().any(|a| is_concrete_ctor(self, &a.body, "Ok"))
                        && arms.iter().any(|a| is_concrete_ctor(self, &a.body, "Err"));
                fn match_arm_diverges(e: &Expr) -> bool {
                    match &e.kind {
                        ExprKind::Return { .. }
                        | ExprKind::Break { value: None, .. }
                        | ExprKind::Continue { .. } => true,
                        ExprKind::Try(inner) => matches!(
                            &inner.kind,
                            ExprKind::Call { callee, .. }
                                if matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Err")
                                )
                        ),
                        ExprKind::Block { block, .. } => {
                            if let Some(t) = block.tail.as_deref() {
                                match_arm_diverges(t)
                            } else {
                                block.stmts.last().is_some_and(|st| match &st.kind {
                                    StmtKind::Expr { expr, .. } => match_arm_diverges(expr),
                                    _ => false,
                                })
                            }
                        }
                        _ => false,
                    }
                }
                arms.iter().any(|a| {
                    if match_arm_diverges(&a.body) {
                        return false;
                    }
                    if has_concrete_some
                        && (super::ast_util::is_bare_none_path(&a.body)
                            || is_concrete_ctor(self, &a.body, "Some"))
                    {
                        return false;
                    }
                    if has_concrete_ok_and_err
                        && (is_concrete_ctor(self, &a.body, "Ok")
                            || is_concrete_ctor(self, &a.body, "Err"))
                    {
                        return false;
                    }
                    self.expr_has_unbound_generic_ret(&a.body)
                })
            }
            ExprKind::Block { block, .. } | ExprKind::Async { body: block, .. } => block
                .tail
                .as_deref()
                .is_some_and(|t| self.expr_has_unbound_generic_ret(t)),
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            }
            | ExprKind::IfLet {
                then_blk,
                else_expr,
                ..
            } => {
                then_blk
                    .tail
                    .as_deref()
                    .is_some_and(|t| self.expr_has_unbound_generic_ret(t))
                    || else_expr
                        .as_deref()
                        .is_some_and(|e| self.expr_has_unbound_generic_ret(e))
            }
            ExprKind::Loop { label, body } => {
                fn collect_blk_breaks<'b>(
                    blk: &'b Block,
                    target: Option<&str>,
                    in_inner_loop: bool,
                    out: &mut Vec<&'b Expr>,
                ) {
                    for st in &blk.stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                collect_expr_breaks(expr, target, in_inner_loop, out);
                            }
                            StmtKind::Let { init, else_blk, .. } => {
                                if let Some(e) = init {
                                    collect_expr_breaks(e, target, in_inner_loop, out);
                                }
                                if let Some(eb) = else_blk {
                                    collect_blk_breaks(eb, target, in_inner_loop, out);
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    if let Some(t) = blk.tail.as_deref() {
                        collect_expr_breaks(t, target, in_inner_loop, out);
                    }
                }
                fn collect_expr_breaks<'b>(
                    e: &'b Expr,
                    target: Option<&str>,
                    in_inner_loop: bool,
                    out: &mut Vec<&'b Expr>,
                ) {
                    match &e.kind {
                        ExprKind::Break {
                            label: bl,
                            value: Some(v),
                        } => {
                            let matches_target = match bl.as_deref() {
                                None => !in_inner_loop,
                                Some(l) => target == Some(l),
                            };
                            if matches_target {
                                out.push(v);
                            }
                        }
                        ExprKind::Block { block, .. } => {
                            collect_blk_breaks(block, target, in_inner_loop, out);
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            collect_expr_breaks(cond, target, in_inner_loop, out);
                            collect_blk_breaks(then_blk, target, in_inner_loop, out);
                            if let Some(ee) = else_expr.as_deref() {
                                collect_expr_breaks(ee, target, in_inner_loop, out);
                            }
                        }
                        ExprKind::IfLet {
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            collect_expr_breaks(scrutinee, target, in_inner_loop, out);
                            collect_blk_breaks(then_blk, target, in_inner_loop, out);
                            if let Some(ee) = else_expr.as_deref() {
                                collect_expr_breaks(ee, target, in_inner_loop, out);
                            }
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            collect_expr_breaks(scrutinee, target, in_inner_loop, out);
                            for a in arms {
                                collect_expr_breaks(&a.body, target, in_inner_loop, out);
                            }
                        }
                        ExprKind::Loop { body: lb, .. }
                        | ExprKind::While { body: lb, .. }
                        | ExprKind::WhileLet { body: lb, .. }
                        | ExprKind::For { body: lb, .. }
                            if target.is_some() =>
                        {
                            collect_blk_breaks(lb, target, true, out);
                        }
                        _ => {}
                    }
                }
                let mut breaks = Vec::new();
                collect_blk_breaks(body, label.as_deref(), false, &mut breaks);
                let is_concrete_some = |this: &mut Self, v: &Expr| {
                    matches!(
                        &v.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && segs.last().map(String::as_str) == Some("Some")
                                )
                                && !super::expr_needs_inference_hint(&args[0])
                                && !this.expr_has_unbound_generic_ret(&args[0])
                    )
                };
                let has_concrete_some = breaks.iter().any(|v| is_concrete_some(self, v));
                breaks.iter().any(|v| {
                    if has_concrete_some
                        && (super::ast_util::is_bare_none_path(v) || is_concrete_some(self, v))
                    {
                        return false;
                    }
                    super::expr_needs_inference_hint(v) || self.expr_has_unbound_generic_ret(v)
                })
            }
            ExprKind::StructLit {
                path,
                ty_args,
                fields,
                ..
            } if args_missing_or_infer(ty_args) => {
                if let Some((egid, v_idx)) = self
                    .sema
                    .resolve_generic_enum_variant_path(path, self.mod_id)
                {
                    let tpl = &self.sema.generic_types[egid.0 as usize];
                    if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                        && let Some(var) = ed.variants.get(v_idx)
                    {
                        let field_mentions = |name: &str| match &var.kind {
                            StructKind::Unit => false,
                            StructKind::Tuple(tfs) => tfs
                                .iter()
                                .any(|tf| type_expr_mentions_ident_directly(&tf.ty, name)),
                            StructKind::Named(nfs) => nfs
                                .iter()
                                .any(|nf| type_expr_mentions_ident_directly(&nf.ty, name)),
                        };
                        if tpl.generics.iter().any(|gp| match gp {
                            GenericParam::Type { name, .. } | GenericParam::Const { name, .. } => {
                                !field_mentions(name)
                            }
                        }) {
                            return true;
                        }
                    }
                } else if let Some(raw_gid) = self.sema.resolve_generic_type_path(path, self.mod_id)
                {
                    let sgid = self.unwrap_generic_type_alias(raw_gid);
                    let tpl = &self.sema.generic_types[sgid.0 as usize];
                    if let crate::rust::sema::generics::GenericTypeKind::Struct(sd) = &tpl.kind
                        && let StructKind::Named(nfs) = &sd.kind
                    {
                        let is_phantom_ty = |te: &TypeExpr| {
                            matches!(
                                &te.kind,
                                TypeExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("PhantomData")
                            )
                        };
                        let non_phantom_mentions = |name: &str| {
                            nfs.iter().any(|nf| {
                                !is_phantom_ty(&nf.ty) && type_expr_mentions_ident(&nf.ty, name)
                            })
                        };
                        if tpl.generics.iter().any(|gp| match gp {
                            GenericParam::Type { name, .. } | GenericParam::Const { name, .. } => {
                                !non_phantom_mentions(name)
                            }
                        }) {
                            return true;
                        }
                    }
                }
                fields
                    .iter()
                    .any(|(_, e)| self.expr_has_unbound_generic_ret(e))
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if segs.len() >= 2 && args_missing_or_infer(ty_args) => {
                if parent_ty_args.is_empty()
                    && self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        .is_some()
                {
                    return true;
                }
                if parent_ty_args.is_empty()
                    && let Some(pty) = self.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let Some((_, _, fdecl, ..)) = self
                        .sema
                        .find_generic_impl_method(pty, segs.last().unwrap())
                    && !fdecl.generics.is_empty()
                {
                    return true;
                }
                false
            }
            ExprKind::Call { callee, args } => {
                if args.iter().any(|a| self.expr_has_unbound_generic_ret(a)) {
                    return true;
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && args_missing_or_infer(parent_ty_args)
                    && args_missing_or_infer(ty_args)
                {
                    if let Some((egid, v_idx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                    {
                        let tpl = &self.sema.generic_types[egid.0 as usize];
                        if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                            && let Some(var) = ed.variants.get(v_idx)
                        {
                            let field_mentions = |name: &str| match &var.kind {
                                StructKind::Unit => false,
                                StructKind::Tuple(tfs) => tfs
                                    .iter()
                                    .any(|tf| type_expr_mentions_ident_directly(&tf.ty, name)),
                                StructKind::Named(nfs) => nfs
                                    .iter()
                                    .any(|nf| type_expr_mentions_ident_directly(&nf.ty, name)),
                            };
                            if tpl.generics.iter().any(|gp| match gp {
                                GenericParam::Type { name, .. }
                                | GenericParam::Const { name, .. } => !field_mentions(name),
                            }) {
                                return true;
                            }
                        }
                    }
                    if segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && let Some(raw_gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let gid = self.unwrap_generic_type_alias(raw_gid)
                        && let Some((_, imp, fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(gid, segs.last().unwrap())
                    {
                        let param_mentions = |name: &str| {
                            fdecl.params.iter().any(|p| match p {
                                FnParam::Typed { ty, .. } => {
                                    let rty = super::ast_util::replace_self_type_expr(
                                        ty,
                                        &imp.block.target,
                                    );
                                    type_expr_mentions_ident(&rty, name)
                                }
                                FnParam::SelfParam { .. } => {
                                    type_expr_mentions_ident(&imp.block.target, name)
                                }
                            })
                        };
                        if imp
                            .block
                            .generics
                            .iter()
                            .chain(fdecl.generics.iter())
                            .any(|gp| match gp {
                                GenericParam::Type { name, .. }
                                | GenericParam::Const { name, .. } => !param_mentions(name),
                            })
                        {
                            return true;
                        }
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        if fn_has_unbound_ret(&self.sema.generic_fns[gfid.0 as usize].decl) {
                            return true;
                        }
                        return args.iter().any(|a| match &a.kind {
                            ExprKind::Closure { body, .. } => {
                                let mut tail = body.as_ref();
                                while let ExprKind::Block { block, .. }
                                | ExprKind::Async { body: block, .. } = &tail.kind
                                {
                                    if let Some(t) = block.tail.as_deref() {
                                        tail = t;
                                    } else {
                                        break;
                                    }
                                }
                                if let ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } = &tail.kind
                                    && let ExprKind::Path { segs: csegs, .. } = &callee.kind
                                    && matches!(
                                        csegs.last().map(String::as_str),
                                        Some("Ok" | "Err" | "Some")
                                    )
                                    && !cargs.is_empty()
                                    && cargs.iter().all(|ca| !super::expr_needs_inference_hint(ca))
                                {
                                    false
                                } else {
                                    self.expr_has_unbound_generic_ret(tail)
                                }
                            }
                            _ => false,
                        });
                    }
                    if self
                        .sema
                        .resolve_generic_type_path(segs, self.mod_id)
                        .is_some()
                        && args.iter().any(|a| {
                            matches!(
                                a.kind,
                                ExprKind::Loop { .. }
                                    | ExprKind::Return { .. }
                                    | ExprKind::Break { .. }
                            )
                        })
                    {
                        return true;
                    }
                    if segs.len() == 2
                        && let Some(shints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        let fn_name = &segs[1];
                        for (btid, _) in shints {
                            if self.sema.traits[btid.0 as usize]
                                .decl
                                .items
                                .iter()
                                .any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == *fn_name && fn_has_unbound_ret(f)
                                    )
                                })
                            {
                                return true;
                            }
                        }
                    }
                    if segs.len() >= 2
                        && let Some(tid) = self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let fn_name = segs.last().unwrap();
                        if self.sema.traits[tid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| {
                                matches!(
                                    it,
                                    TraitItem::Fn(f)
                                        if f.name == *fn_name
                                            && (!matches!(
                                                f.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            ) || fn_has_unbound_ret(f))
                                )
                            })
                        {
                            return true;
                        }
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let eff_gid = self.unwrap_generic_type_alias(gid);
                        let fn_name = segs.last().unwrap();
                        if let Some((_, imp, fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, fn_name)
                        {
                            if fn_has_unbound_ret(&fdecl) {
                                return true;
                            }
                            if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
                                return imp.block.generics.iter().any(|gp| match gp {
                                    GenericParam::Type { name, .. }
                                    | GenericParam::Const { name, .. } => {
                                        !fdecl.params.iter().any(|p| match p {
                                            FnParam::Typed { ty, .. } => {
                                                type_expr_mentions_ident_directly(ty, name)
                                                    || (type_expr_mentions_ident_directly(
                                                        ty, "Self",
                                                    ) && type_expr_mentions_ident_directly(
                                                        &imp.block.target,
                                                        name,
                                                    ))
                                            }
                                            FnParam::SelfParam { .. } => true,
                                        })
                                    }
                                });
                            }
                            return false;
                        }
                        if parent_ty_args.is_empty()
                            && !self.sema.generic_types[eff_gid.0 as usize]
                                .generics
                                .is_empty()
                        {
                            return true;
                        }
                        return false;
                    }
                    if segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && let Some(pty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some((_, _, fdecl, ..)) = self
                            .sema
                            .find_generic_impl_method(pty, segs.last().unwrap())
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(pty, segs.last().unwrap(), None)
                            })
                        && fn_has_unbound_ret(&fdecl)
                    {
                        return true;
                    }
                }
                false
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ty_args,
            } if args_missing_or_infer(ty_args) => {
                // If an argument is an un-turbofished generic method path (e.g.
                // `meta.value().and_then(ParseBuffer::parse)`), the call's return type
                // requires an outer inference hint.
                if args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args: ata }
                            if parent_ty_args.is_empty()
                                && ata.is_empty()
                                && (self.sema.resolve_generic_fn_path(segs, self.mod_id).is_some()
                                    || (segs.len() >= 2
                                        && self
                                            .sema
                                            .resolve_type_path_or_assoc(
                                                &segs[..segs.len() - 1],
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .and_then(|ct| {
                                                self.sema
                                                    .find_generic_impl_method(ct, segs.last().unwrap())
                                            })
                                            .is_some_and(|(_, _, fd, _, _, _)| !fd.generics.is_empty())))
                    )
                }) {
                    return true;
                }
                if method == "collect"
                    && ty_args.len() == 1
                    && !super::expr_needs_inference_hint(receiver)
                    && !self.expr_has_unbound_generic_ret(receiver)
                    && matches!(
                        &ty_args[0],
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: pa },
                            ..
                        }) if pa.len() == 1
                            && !matches!(
                                segs.last().map(String::as_str),
                                Some("Result" | "Option")
                            )
                    )
                {
                    return false;
                }
                if method == "upcast" && args.len() == 1 {
                    return true;
                }
                if matches!(
                    method.as_str(),
                    "alloc_from_iter" | "alloc_index_slice_from_iter"
                ) && args.len() == 1
                    && self.expr_has_unbound_generic_ret(&args[0])
                {
                    return true;
                }
                if args.is_empty()
                    && matches!(
                        method.as_str(),
                        "into"
                            | "try_into"
                            | "parse"
                            | "collect"
                            | "try_collect"
                            | "unzip"
                            | "rinto"
                            | "cast"
                            | "downcast"
                            | "downcast_ref"
                            | "downcast_mut"
                            | "try_unwrap"
                            | "align_to"
                            | "align_to_mut"
                            | "into_resource"
                            | "as_array"
                            | "as_array_mut"
                            | "as_mut_array"
                            | "first_chunk"
                            | "first_chunk_mut"
                            | "last_chunk"
                            | "last_chunk_mut"
                            | "split_first_chunk"
                            | "split_first_chunk_mut"
                            | "split_last_chunk"
                            | "split_last_chunk_mut"
                    )
                {
                    return true;
                }
                if args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args }
                            if parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && self.sema.resolve_generic_fn_path(segs, self.mod_id).is_some()
                    )
                }) {
                    return true;
                }
                if matches!(
                    method.as_str(),
                    "unwrap"
                        | "expect"
                        | "ok"
                        | "optional"
                        | "err"
                        | "unwrap_or"
                        | "unwrap_or_default"
                        | "unwrap_or_else"
                        | "map_err"
                        | "ok_or"
                        | "ok_or_else"
                        | "and_then"
                        | "or_else"
                        | "transpose"
                        | "context"
                        | "with_context"
                        | "read_error"
                ) && self.expr_has_unbound_generic_ret(receiver)
                {
                    return true;
                }
                if matches!(method.as_str(), "map_or" | "unwrap_or")
                    && args
                        .first()
                        .is_some_and(|a| self.expr_has_unbound_generic_ret(a))
                {
                    return true;
                }
                if matches!(
                    method.as_str(),
                    "map"
                        | "filter_map"
                        | "and_then"
                        | "or_else"
                        | "map_err"
                        | "then"
                        | "map_or"
                        | "map_or_else"
                        | "unwrap_or_else"
                ) && let Some(ExprKind::Closure {
                    params: cparams,
                    body,
                    ..
                }) = args.last().map(|a| &a.kind)
                {
                    let mut inner_body = body.as_ref();
                    while let ExprKind::Block { block, .. } | ExprKind::Async { body: block, .. } =
                        &inner_body.kind
                    {
                        if let Some(t) = block.tail.as_deref() {
                            inner_body = t;
                        } else {
                            break;
                        }
                    }
                    let mark = self.hint_env.len();
                    if cparams.len() == 1
                        && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                    {
                        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                        if let TypeKind::Enum(et) = self.sema.types.get(rty).clone() {
                            let vname = if matches!(method.as_str(), "or_else" | "map_err") {
                                "Err"
                            } else {
                                "Some"
                            };
                            let payload = et
                                .variants
                                .iter()
                                .find(|v| {
                                    (v.name == vname || (vname == "Some" && v.name == "Ok"))
                                        && v.fields.len() == 1
                                })
                                .map(|v| v.fields[0].ty);
                            if let Some(pty) = payload {
                                self.push_pat_hint_bindings(&cparams[0].pat, pty, "");
                            }
                        }
                    }
                    let res = self.expr_has_unbound_generic_ret(inner_body);
                    self.hint_env.truncate(mark);
                    if res {
                        return true;
                    }
                }
                if args.iter().any(|a| {
                    matches!(
                        &a.kind,
                        ExprKind::Path { segs, parent_ty_args, ty_args }
                            if segs.len() >= 2
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && (self.sema.resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id).is_some()
                                    || self.sema.resolve_trait_path(&segs[..segs.len() - 1], self.mod_id).is_some_and(|tid| {
                                        !self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                                    }))
                    )
                }) {
                    return true;
                }
                let Some(rty) = self.quick_infer_expr_ty(receiver) else {
                    if let ExprKind::MethodCall {
                        receiver: r2,
                        method: m2,
                        ..
                    } = &receiver.kind
                        && let Some(r2_ty_raw) = self.quick_infer_expr_ty(r2)
                    {
                        let r2_ty = self.sema.types.deref_inner(r2_ty_raw).unwrap_or(r2_ty_raw);
                        if let Some((_, _, f2decl, _, f2mod, _)) = self
                            .sema
                            .find_generic_impl_method(r2_ty, m2)
                            .or_else(|| self.sema.find_trait_impl_method(r2_ty, m2, None))
                            && let Some(TypeExpr {
                                kind: TypeExprKind::ImplTrait { bounds, .. },
                                ..
                            }) = &f2decl.ret
                        {
                            for bp in bounds {
                                if let Some(btid) = self.sema.resolve_trait_path(bp, f2mod)
                                    && let Some(TraitItem::Fn(tf)) =
                                        self.sema.traits[btid.0 as usize].decl.items.iter().find(
                                            |it| matches!(it, TraitItem::Fn(f) if f.name == *method),
                                        )
                                    && fn_has_unbound_ret(tf)
                                {
                                    return true;
                                }
                            }
                        }
                    }
                    if method == "upcast" {
                        return true;
                    }
                    return self.expr_has_unbound_generic_ret(receiver);
                };
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                let mut cur = rty;
                for _ in 0..5 {
                    if let Some((_, _, fdecl, ..)) = self.sema.find_generic_impl_method(cur, method)
                    {
                        if fn_has_unbound_ret(&fdecl) {
                            return true;
                        }
                        if !fdecl.generics.is_empty()
                            && args.iter().any(|a| match &a.kind {
                                ExprKind::Closure { body, .. } => {
                                    self.expr_has_unbound_generic_ret(body)
                                }
                                _ => false,
                            })
                        {
                            return true;
                        }
                    }
                    let mut found_trait_m = None;
                    let mut mcur = Some(self.mod_id);
                    while let Some(mid) = mcur {
                        let mut scope_tids: Vec<TraitId> =
                            self.sema.modules[mid].traits.values().copied().collect();
                        scope_tids.sort_unstable();
                        for tid in scope_tids {
                            let tr = &self.sema.traits[tid.0 as usize];
                            if let Some(tf) = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(f)
                                    if f.name == *method
                                        && f.params.len() == args.len() + 1
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        ) =>
                                {
                                    Some(f)
                                }
                                _ => None,
                            }) {
                                let has_unbound_tr_ret = !tr.decl.generics.is_empty()
                                    && tf.ret.as_ref().is_some_and(|ret_te| {
                                        tr.decl.generics.iter().any(|gp| match gp {
                                            GenericParam::Type { name, .. }
                                            | GenericParam::Const { name, .. } => {
                                                type_expr_mentions_ident(ret_te, name)
                                                    && !tf.params.iter().any(|p| match p {
                                                        FnParam::Typed { ty, .. } => {
                                                            type_expr_mentions_ident_directly(
                                                                ty, name,
                                                            )
                                                        }
                                                        FnParam::SelfParam { .. } => false,
                                                    })
                                            }
                                        })
                                    });
                                let mut base_cur = cur;
                                while let Some(inner) = self.sema.types.deref_inner(base_cur) {
                                    base_cur = inner;
                                }
                                if has_unbound_tr_ret
                                    && self.sema.get_inherent_method(cur, method).is_none()
                                    && self.sema.find_generic_impl_method(cur, method).is_none()
                                    && self
                                        .sema
                                        .find_trait_impl_method(cur, method, Some(tid))
                                        .is_none()
                                    && (base_cur == cur
                                        || (self
                                            .sema
                                            .get_inherent_method(base_cur, method)
                                            .is_none()
                                            && self
                                                .sema
                                                .find_generic_impl_method(base_cur, method)
                                                .is_none()
                                            && self
                                                .sema
                                                .find_trait_impl_method(base_cur, method, Some(tid))
                                                .is_none()))
                                {
                                    return true;
                                }
                                if let Some(m) =
                                    self.sema.find_trait_impl_method(cur, method, Some(tid))
                                {
                                    found_trait_m = Some(m);
                                    break;
                                }
                            }
                        }
                        if found_trait_m.is_some() {
                            break;
                        }
                        mcur = self.sema.modules[mid].parent;
                    }
                    if found_trait_m.is_none()
                        && let Some(pmid) = self.sema.prelude_mod_id
                    {
                        let mut scope_tids: Vec<TraitId> =
                            self.sema.modules[pmid].traits.values().copied().collect();
                        scope_tids.sort_unstable();
                        for tid in scope_tids {
                            let tr = &self.sema.traits[tid.0 as usize];
                            if let Some(tf) = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(f)
                                    if f.name == *method
                                        && f.params.len() == args.len() + 1
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        ) =>
                                {
                                    Some(f)
                                }
                                _ => None,
                            }) {
                                let has_unbound_tr_ret = !tr.decl.generics.is_empty()
                                    && tf.ret.as_ref().is_some_and(|ret_te| {
                                        tr.decl.generics.iter().any(|gp| match gp {
                                            GenericParam::Type { name, .. }
                                            | GenericParam::Const { name, .. } => {
                                                type_expr_mentions_ident(ret_te, name)
                                                    && !tf.params.iter().any(|p| match p {
                                                        FnParam::Typed { ty, .. } => {
                                                            type_expr_mentions_ident_directly(
                                                                ty, name,
                                                            )
                                                        }
                                                        FnParam::SelfParam { .. } => false,
                                                    })
                                            }
                                        })
                                    });
                                let mut base_cur = cur;
                                while let Some(inner) = self.sema.types.deref_inner(base_cur) {
                                    base_cur = inner;
                                }
                                if has_unbound_tr_ret
                                    && self.sema.get_inherent_method(cur, method).is_none()
                                    && self.sema.find_generic_impl_method(cur, method).is_none()
                                    && self
                                        .sema
                                        .find_trait_impl_method(cur, method, Some(tid))
                                        .is_none()
                                    && (base_cur == cur
                                        || (self
                                            .sema
                                            .get_inherent_method(base_cur, method)
                                            .is_none()
                                            && self
                                                .sema
                                                .find_generic_impl_method(base_cur, method)
                                                .is_none()
                                            && self
                                                .sema
                                                .find_trait_impl_method(base_cur, method, Some(tid))
                                                .is_none()))
                                {
                                    return true;
                                }
                                if let Some(m) =
                                    self.sema.find_trait_impl_method(cur, method, Some(tid))
                                {
                                    found_trait_m = Some(m);
                                    break;
                                }
                            }
                        }
                    }
                    if found_trait_m.is_none() {
                        found_trait_m = self.sema.find_trait_impl_method(cur, method, None);
                    }
                    if let Some((imp_idx, imp_subst, fdecl, ..)) = found_trait_m {
                        if fn_has_unbound_ret(&fdecl) {
                            return true;
                        }
                        if !fdecl.generics.is_empty()
                            && args.iter().any(|a| {
                                fn ends_in_diverging_async(e: &Expr) -> bool {
                                    match &e.kind {
                                        ExprKind::Block { block, .. } => block
                                            .tail
                                            .as_deref()
                                            .is_some_and(ends_in_diverging_async),
                                        ExprKind::Async {
                                            ret: None, body, ..
                                        } => {
                                            if let Some(t) = body.tail.as_deref() {
                                                matches!(t.kind, ExprKind::Loop { .. })
                                            } else {
                                                body.stmts.last().is_some_and(|st| matches!(
                                                    &st.kind,
                                                    StmtKind::Expr { expr, .. }
                                                        if matches!(expr.kind, ExprKind::Loop { .. })
                                                ))
                                            }
                                        }
                                        _ => false,
                                    }
                                }
                                ends_in_diverging_async(a)
                            })
                        {
                            return true;
                        }
                        if let Some(ref ret_te) = fdecl.ret
                            && self.sema.trait_impls[imp_idx]
                                .block
                                .generics
                                .iter()
                                .any(|gp| match gp {
                                    GenericParam::Type { name, .. } => {
                                        !imp_subst.types.contains_key(name)
                                            && type_expr_mentions_ident(ret_te, name)
                                    }
                                    GenericParam::Const { name, .. } => {
                                        !imp_subst.consts.contains_key(name)
                                            && type_expr_mentions_ident(ret_te, name)
                                    }
                                })
                        {
                            return true;
                        }
                        // Multiple impls of a generic trait on `cur` (e.g. `impl GetFeature<()>`,
                        // `impl GetFeature<Aes>`, `impl<A, B> GetFeature<(A, B)>` for `Values`)
                        // make the return type depend on the outer expected type.
                        if let Some(tid) = self.sema.trait_impls[imp_idx].trait_id
                            && !self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                        {
                            self.sema.sync_trait_impl_index();
                            let cand_idxs = self
                                .sema
                                .trait_impls_by_trait
                                .get(&tid)
                                .cloned()
                                .unwrap_or_default();
                            let mut count = 0usize;
                            for i in cand_idxs {
                                let (rt, gens, tgt, imod) = {
                                    let imp = &self.sema.trait_impls[i];
                                    (
                                        imp.resolved_target,
                                        imp.block.generics.clone(),
                                        imp.block.target.clone(),
                                        imp.mod_id,
                                    )
                                };
                                let matches_cur = rt == Some(cur)
                                    || (rt.is_none()
                                        && self
                                            .sema
                                            .match_impl_target(&gens, &tgt, cur, imod)
                                            .is_some());
                                if matches_cur {
                                    count += 1;
                                    if count >= 2 {
                                        return true;
                                    }
                                }
                            }
                        }
                    }
                    if let TypeKind::Array { elem, .. } = *self.sema.types.get(cur) {
                        let sl = self.sema.types.intern_slice(elem);
                        if let Some((_, _, fdecl, ..)) =
                            self.sema.find_trait_impl_method(sl, method, None)
                            && fn_has_unbound_ret(&fdecl)
                        {
                            return true;
                        }
                    }
                    if let Some(inner) = self.sema.types.deref_inner(cur) {
                        cur = inner;
                    } else if let Some(dtid) = deref_tid
                        && let Some(target) =
                            self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                        && target != cur
                    {
                        cur = target;
                    } else {
                        break;
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub(super) fn infer_for_iter_elem_ty(
        &mut self,
        iter: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        if let ExprKind::Try(inner) = &iter.kind
            && let Some(ity) = self.quick_infer_expr_ty_ex(inner, default_nums)
            && let TypeKind::Enum(et) = self.sema.types.get(ity).clone()
            && let Some(v) = et
                .variants
                .iter()
                .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
        {
            let payload = v.fields[0].ty;
            let inner_p = self.sema.types.deref_inner(payload).unwrap_or(payload);
            let elem =
                self.sema
                    .vec_elem_ty(inner_p)
                    .or_else(|| match self.sema.types.get(inner_p) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    });
            if let Some(e) = elem {
                return Some(if self.sema.types.deref_inner(payload).is_some() {
                    self.sema.types.intern_ref(false, e)
                } else {
                    e
                });
            }
            let unboxed = self
                .sema
                .box_inner_ty(inner_p)
                .or_else(|| self.sema.types.deref_inner(inner_p))
                .unwrap_or(inner_p);
            if let TypeKind::DynTrait(dt) = self.sema.types.get(unboxed).clone()
                && let Some(&(_, item_ty)) = dt.assoc_bindings.iter().find(|(k, _)| k == "Item")
            {
                return Some(item_ty);
            }
            if let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                && let Some(item_ty) = self
                    .sema
                    .resolve_assoc_type(payload, Some(iter_tid), "Item")
            {
                return Some(item_ty);
            }
        }
        if let ExprKind::Call { callee, args } = &iter.kind
            && args.len() == 2
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("zip")
            && let Some(e0) = self.infer_for_iter_elem_ty(&args[0], default_nums)
            && let Some(e1) = self.infer_for_iter_elem_ty(&args[1], default_nums)
        {
            return Some(self.sema.types.intern_tuple(vec![e0, e1]));
        }
        if let ExprKind::Call { callee, args } = &iter.kind
            && args.len() == 2
            && let ExprKind::Path { segs, .. } = &callee.kind
            && segs.last().map(String::as_str) == Some("elaborate")
            && let Some(e1) = self.infer_for_iter_elem_ty(&args[1], default_nums)
        {
            return Some(e1);
        }
        if let ExprKind::Range { start, end, .. } = &iter.kind {
            return start
                .as_deref()
                .and_then(|e| self.quick_infer_expr_ty_ex(e, false))
                .or_else(|| {
                    end.as_deref()
                        .and_then(|e| self.quick_infer_expr_ty_ex(e, false))
                })
                .or_else(|| {
                    if default_nums {
                        start
                            .as_deref()
                            .and_then(|e| self.quick_infer_expr_ty_ex(e, true))
                            .or_else(|| {
                                end.as_deref()
                                    .and_then(|e| self.quick_infer_expr_ty_ex(e, true))
                            })
                    } else {
                        None
                    }
                });
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            args,
            ..
        } = &iter.kind
            && args.is_empty()
            && matches!(method.as_str(), "iter_enumerated" | "iter_enumerated_mut")
            && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
        {
            let mut cur = rty;
            while let Some(inner) = self.sema.types.deref_inner(cur) {
                cur = inner;
            }
            if let Some((gid, margs)) = self.sema.mono_type_origin.get(&cur).cloned()
                && matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "IndexVec" | "IndexSlice"
                )
                && margs.len() >= 2
                && let (&MonoArg::Type(it), &MonoArg::Type(et)) = (&margs[0], &margs[1])
            {
                let er = self
                    .sema
                    .types
                    .intern_ref(method == "iter_enumerated_mut", et);
                return Some(self.sema.types.intern_tuple(vec![it, er]));
            }
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            args,
            ..
        } = &iter.kind
        {
            if matches!(
                method.as_str(),
                "iter_instantiated" | "iter_instantiated_copied"
            ) && args.len() == 2
            {
                // `EarlyBinder<I, Iter>::iter_instantiated(cx, args)` yields `Unnormalized<I, Iter::Item>`,
                // including when `receiver` is a method call returning `EarlyBinder<I, impl IntoIterator<Item = T>>`.
                let mut eb_info: Option<(GenericTypeId, TypeId, TypeId)> = None;
                if let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                    && let Some((eb_gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                    && margs.len() == 2
                    && let (MonoArg::Type(i_ty), MonoArg::Type(iter_ty)) = (&margs[0], &margs[1])
                    && let Some(raw_item) = self
                        .sema
                        .traits
                        .iter()
                        .enumerate()
                        .find_map(|(ti, tr)| {
                            (tr.decl.name == "SliceLike").then_some(TraitId(ti as u32))
                        })
                        .and_then(|sl_tid| {
                            self.sema.resolve_assoc_type(*iter_ty, Some(sl_tid), "Item")
                        })
                        .or_else(|| {
                            let ii_tid = self.sema.core_trait_id("iter", "IntoIterator")?;
                            self.sema.resolve_assoc_type(*iter_ty, Some(ii_tid), "Item")
                        })
                {
                    let item_ty = if method == "iter_instantiated_copied" {
                        self.sema.types.deref_inner(raw_item).unwrap_or(raw_item)
                    } else {
                        raw_item
                    };
                    eb_info = Some((eb_gid, *i_ty, item_ty));
                } else if let ExprKind::MethodCall {
                    receiver: r2,
                    method: m2,
                    ..
                } = &receiver.kind
                    && let Some(r2_ty_raw) = self.quick_infer_expr_ty_ex(r2, default_nums)
                {
                    let r2_ty = self.sema.types.deref_inner(r2_ty_raw).unwrap_or(r2_ty_raw);
                    if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                        .sema
                        .find_generic_impl_method(r2_ty, m2)
                        .or_else(|| self.sema.find_trait_impl_method(r2_ty, m2, None))
                        && let Some(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: rsegs,
                                    args: rargs,
                                },
                            ..
                        }) = &fdecl.ret
                        && let Some(raw_eb_gid) = self.sema.resolve_generic_type_path(rsegs, fn_mod)
                    {
                        let eb_gid = self.unwrap_generic_type_alias(raw_eb_gid);
                        let i_ty_opt = if rargs.len() == 2
                            && let GenericArg::Type(i_te) = &rargs[0]
                        {
                            self.try_resolve_under(
                                i_te,
                                fn_mod,
                                Some(r2_ty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            )
                        } else if rargs.len() == 1 {
                            Some(r2_ty)
                        } else {
                            None
                        };
                        let iter_arg = rargs.last();
                        if let Some(i_ty) = i_ty_opt
                            && let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::ImplTrait { assoc_bounds, .. },
                                ..
                            })) = iter_arg
                            && let Some((_, _, item_te)) =
                                assoc_bounds.iter().find(|(tp, an, _)| {
                                    an == "Item"
                                        && matches!(
                                            tp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        )
                                })
                            && let Some(raw_item) = self.try_resolve_under(
                                item_te,
                                fn_mod,
                                Some(r2_ty),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            )
                        {
                            let item_ty = if method == "iter_instantiated_copied" {
                                self.sema.types.deref_inner(raw_item).unwrap_or(raw_item)
                            } else {
                                raw_item
                            };
                            eb_info = Some((eb_gid, i_ty, item_ty));
                        }
                    }
                }
                if let Some((eb_gid, i_ty, item_ty)) = eb_info {
                    let eb_mod = self.sema.generic_types[eb_gid.0 as usize].mod_id;
                    let eb_root = self.sema.modules[eb_mod].crate_root;
                    if let Some(un_gid) = self
                        .sema
                        .resolve_generic_type_path(&[String::from("Unnormalized")], eb_mod)
                        .or_else(|| {
                            self.sema
                                .resolve_generic_type_path(&[String::from("Unnormalized")], eb_root)
                        })
                        .map(|g| self.unwrap_generic_type_alias(g))
                        && self.sema.generic_types[un_gid.0 as usize].generics.len() == 2
                        && let Ok(un_ty) = self.sema.instantiate_generic_type_mono(
                            un_gid,
                            vec![MonoArg::Type(i_ty), MonoArg::Type(item_ty)],
                            iter.span,
                        )
                    {
                        return Some(un_ty);
                    }
                    return Some(item_ty);
                }
            }
            if args.is_empty() {
                if method == "enumerate"
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(self.sema.types.intern_tuple(vec![TY_USIZE, inner_elem]));
                }
                if matches!(method.as_str(), "rev" | "peekable" | "fuse")
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(inner_elem);
                }
            }
            if matches!(
                method.as_str(),
                "split"
                    | "rsplit"
                    | "split_terminator"
                    | "rsplit_terminator"
                    | "split_inclusive"
                    | "splitn"
                    | "rsplitn"
                    | "split_whitespace"
                    | "split_ascii_whitespace"
                    | "lines"
            ) && let Some(rty) = self.quick_infer_expr_ty(receiver)
            {
                let base = self.sema.types.deref_inner(rty).unwrap_or(rty);
                let is_str =
                    self.sema.types.is_str_ref(rty)
                        || base == TY_STR
                        || self.sema.core_string_ty() == Some(base)
                        || self.sema.core_trait_id("ops", "Deref").and_then(|dtid| {
                            self.sema.resolve_assoc_type(base, Some(dtid), "Target")
                        }) == Some(TY_STR);
                if is_str {
                    return Some(TY_STR_REF);
                }
            }
            if args.is_empty() {
                if matches!(method.as_str(), "iter" | "iter_mut")
                    && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    if method == "iter" {
                        // Trait-defined `iter(self)` on a receiver type (e.g. `SliceLike::iter` on
                        // `I::LocalDefIds = &[LocalDefId]` yielding `LocalDefId` rather than `&LocalDefId`).
                        let mut bound_tids: Vec<TraitId> = self
                            .assoc_ty_param_bounds
                            .get(&rty)
                            .cloned()
                            .unwrap_or_default();
                        let mut mcur = Some(self.mod_id);
                        while let Some(mid) = mcur {
                            for &tid in self.sema.modules[mid].traits.values() {
                                if !bound_tids.contains(&tid) {
                                    bound_tids.push(tid);
                                }
                            }
                            if !self.sema.modules[mid].is_transparent_scope {
                                break;
                            }
                            mcur = self.sema.modules[mid].parent;
                        }
                        for tid in bound_tids {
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
                            if has_by_val_iter
                                && self
                                    .sema
                                    .find_trait_impl_method(rty, "iter", Some(tid))
                                    .is_some()
                                && let Some(item_ty) =
                                    self.sema.resolve_assoc_type(rty, Some(tid), "Item")
                            {
                                return Some(item_ty);
                            }
                        }
                    }
                    let mut inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let mut elem = None;
                    for _ in 0..4 {
                        elem = self.sema.vec_elem_ty(inner).or_else(|| {
                            match self.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                _ => None,
                            }
                        });
                        if elem.is_some() {
                            break;
                        }
                        if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                            && let Some(dt) =
                                self.sema.resolve_assoc_type(inner, Some(dtid), "Target")
                            && dt != inner
                        {
                            inner = dt;
                        } else {
                            break;
                        }
                    }
                    if let Some(e) = elem {
                        return Some(self.sema.types.intern_ref(method == "iter_mut", e));
                    }
                }
                if matches!(method.as_str(), "copied" | "cloned")
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(
                        self.sema
                            .types
                            .deref_inner(inner_elem)
                            .unwrap_or(inner_elem),
                    );
                }
                if matches!(
                    method.as_str(),
                    "bytes" | "chars" | "char_indices" | "encode_utf16"
                ) && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    if matches!(self.sema.types.get(inner), TypeKind::Str)
                        || self.sema.is_string_ty(inner)
                    {
                        return Some(match method.as_str() {
                            "bytes" => TY_U8,
                            "chars" => TY_CHAR,
                            "encode_utf16" => TY_U16,
                            _ => self.sema.types.intern_tuple(vec![TY_USIZE, TY_CHAR]),
                        });
                    }
                }
            } else if args.len() == 1 {
                if matches!(
                    method.as_str(),
                    "split"
                        | "rsplit"
                        | "split_inclusive"
                        | "split_terminator"
                        | "rsplit_terminator"
                ) && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    let mut inner = rty;
                    while let Some(d) = self.sema.types.deref_inner(inner) {
                        inner = d;
                    }
                    if matches!(self.sema.types.get(inner), TypeKind::Str)
                        || self.sema.is_string_ty(inner)
                    {
                        return Some(TY_STR_REF);
                    }
                }
                if method == "drain"
                    && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
                {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    if let Some(e) = self.sema.vec_elem_ty(inner).or_else(|| {
                        self.sema
                            .mono_type_origin
                            .get(&inner)
                            .and_then(|(gid, ma)| {
                                if self.sema.generic_types[gid.0 as usize].name == "VecDeque"
                                    && let Some(&MonoArg::Type(e)) = ma.first()
                                {
                                    Some(e)
                                } else {
                                    None
                                }
                            })
                    }) {
                        return Some(e);
                    }
                }
                if method == "zip"
                    && let Some(lhs_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                    && let Some(rhs_elem) = self.infer_for_iter_elem_ty(&args[0], default_nums)
                {
                    return Some(self.sema.types.intern_tuple(vec![lhs_elem, rhs_elem]));
                }
                if method == "chain"
                    && let Some(inner_elem) = self
                        .infer_for_iter_elem_ty(receiver, default_nums)
                        .or_else(|| self.infer_for_iter_elem_ty(&args[0], default_nums))
                {
                    return Some(inner_elem);
                }
                if matches!(method.as_str(), "filter" | "take" | "skip" | "inspect")
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    return Some(inner_elem);
                }
                if method == "flat_map"
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.len() == 1
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&cparams[0].pat, inner_elem, "");
                    let mapped = self.quick_infer_expr_ty_ex(cbody, default_nums);
                    self.hint_env.truncate(mark);
                    if let Some(mt) = mapped {
                        if let Some(ve) = self.sema.vec_elem_ty(mt) {
                            return Some(ve);
                        }
                        if let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                            && let Some(item_ty) =
                                self.sema.resolve_assoc_type(mt, Some(ii_tid), "Item")
                        {
                            return Some(item_ty);
                        }
                    }
                }
                if method == "map" && args.len() == 1 {
                    let inner_elem = self.infer_for_iter_elem_ty(receiver, default_nums);
                    if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                        && cparams.len() == 1
                    {
                        let mark = self.hint_env.len();
                        if let Some(ie) = inner_elem {
                            self.push_pat_hint_bindings(&cparams[0].pat, ie, "");
                        } else {
                            self.push_pat_shadow_none(&cparams[0].pat, "");
                        }
                        let mapped = self.quick_infer_expr_ty_ex(cbody, default_nums);
                        self.hint_env.truncate(mark);
                        if let Some(mt) = mapped {
                            return Some(mt);
                        }
                    } else if let Some(inner_elem) = inner_elem
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &args[0].kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        if segs.last().map(String::as_str) == Some("Some")
                            && let Some(ogid) = self.sema.core_option_gid()
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(inner_elem)],
                                iter.span,
                            )
                        {
                            return Some(ot);
                        }
                        if let Some(st_ty) = self
                            .sema
                            .resolve_type_path(segs, self.mod_id, self.self_ty)
                            .filter(|&st_ty| {
                                matches!(self.sema.types.get(st_ty), TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1)
                            })
                        {
                            return Some(st_ty);
                        }
                        if let Some((ety, _)) =
                            self.sema
                                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        {
                            return Some(ety);
                        }
                        if let Some(fid) =
                            self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                        {
                            return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                        }
                        if segs.len() >= 2
                            && let Some(pty) = self.sema.resolve_type_path(
                                &segs[..segs.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            )
                        {
                            let fname = segs.last().unwrap().as_str();
                            if let Some(fid) = self.sema.get_inherent_method(pty, fname) {
                                return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                            }
                            if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                self.sema.find_generic_impl_method(pty, fname)
                                && let Some(ret_te) = &fdecl.ret
                                && let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    imp_mod,
                                    Some(pty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                            {
                                return Some(rt);
                            }
                            if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                self.sema.find_trait_impl_method(pty, fname, None)
                                && let Some(ret_te) = &fdecl.ret
                                && let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    fn_mod,
                                    Some(pty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                )
                            {
                                return Some(rt);
                            }
                        } else if segs.len() >= 2
                            && let Some(gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            let target_gid = self.unwrap_generic_type_alias(gid);
                            let mut cur = inner_elem;
                            let mut recv_ty = None;
                            for _ in 0..4 {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&cur)
                                    .is_some_and(|(og, _)| *og == target_gid)
                                {
                                    recv_ty = Some(cur);
                                    break;
                                }
                                if let Some(inner) = self.sema.types.deref_inner(cur) {
                                    cur = inner;
                                } else {
                                    break;
                                }
                            }
                            if let Some(pty) = recv_ty {
                                let fname = segs.last().unwrap().as_str();
                                if let Some(fid) = self.sema.get_inherent_method(pty, fname) {
                                    return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                                }
                                if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                    self.sema.find_generic_impl_method(pty, fname)
                                    && let Some(ret_te) = &fdecl.ret
                                    && let Some(rt) = self.try_resolve_under(
                                        ret_te,
                                        imp_mod,
                                        Some(pty),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                {
                                    return Some(rt);
                                }
                                if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                    self.sema.find_trait_impl_method(pty, fname, None)
                                    && let Some(ret_te) = &fdecl.ret
                                    && let Some(rt) = self.try_resolve_under(
                                        ret_te,
                                        fn_mod,
                                        Some(pty),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                {
                                    return Some(rt);
                                }
                            }
                        }
                    }
                }
                if method == "filter_map"
                    && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
                {
                    let opt_ty = if let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                        && cparams.len() == 1
                    {
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&cparams[0].pat, inner_elem, "");
                        let mapped = self.quick_infer_expr_ty_ex(cbody, default_nums);
                        self.hint_env.truncate(mark);
                        mapped
                    } else if let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &args[0].kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        if let Some(fid) =
                            self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                        {
                            Some(self.sema.fn_sigs[fid.0 as usize].ret)
                        } else if segs.len() >= 2
                            && let Some(gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            let target_gid = self.unwrap_generic_type_alias(gid);
                            let mut cur = inner_elem;
                            let mut recv_ty = None;
                            for _ in 0..4 {
                                if self
                                    .sema
                                    .mono_type_origin
                                    .get(&cur)
                                    .is_some_and(|(og, _)| *og == target_gid)
                                {
                                    recv_ty = Some(cur);
                                    break;
                                }
                                if let Some(d) = self.sema.types.deref_inner(cur) {
                                    cur = d;
                                } else {
                                    break;
                                }
                            }
                            let mname = segs.last().unwrap();
                            recv_ty.and_then(|rt| {
                                if let Some(fid) = self.sema.get_inherent_method(rt, mname) {
                                    Some(self.sema.fn_sigs[fid.0 as usize].ret)
                                } else if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                    self.sema.find_generic_impl_method(rt, mname)
                                    && fdecl.generics.is_empty()
                                    && let Some(ret_te) = &fdecl.ret
                                {
                                    self.try_resolve_under(
                                        ret_te,
                                        fn_mod,
                                        Some(rt),
                                        Some(&imp_subst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    )
                                } else {
                                    None
                                }
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(ot) = opt_ty
                        && let TypeKind::Enum(et) = self.sema.types.get(ot).clone()
                        && let Some(sv) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                    {
                        return Some(sv.fields[0].ty);
                    }
                }
            }
            // Generic impl method returning `impl Iterator<Item = T>` (e.g. `ChildGraph<T>::iter`).
            if let Some(rty_raw) = self.quick_infer_expr_ty_ex(receiver, default_nums) {
                let mut cur = rty_raw;
                loop {
                    if let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                        self.sema.find_generic_impl_method(cur, method)
                        && fdecl.generics.is_empty()
                        && fdecl
                            .ret
                            .as_ref()
                            .is_some_and(crate::rust::sema::type_expr_has_impl_trait)
                    {
                        let impl_gens = self.sema.generic_impls[impl_idx].block.generics.clone();
                        let mut mono_args = Vec::with_capacity(impl_gens.len());
                        for gp in &impl_gens {
                            match gp {
                                GenericParam::Type { name, .. } => {
                                    if let Some(&tid) = imp_subst.types.get(name) {
                                        mono_args.push(MonoArg::Type(tid));
                                    }
                                }
                                GenericParam::Const { name, .. } => {
                                    if let Some(&(val, _)) = imp_subst.consts.get(name) {
                                        mono_args.push(MonoArg::Const(val));
                                    }
                                }
                            }
                        }
                        if let Ok(fid) = self.sema.instantiate_mono_fn(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: method.clone(),
                            },
                            mono_args,
                            imp_mod,
                            imp_file,
                            Some(cur),
                            &fdecl,
                            &fattrs,
                            imp_subst,
                            iter.span,
                        ) {
                            if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                                self.sema.errors.push(e);
                            }
                            let rpit_ret = self.sema.fn_sigs[fid.0 as usize].ret;
                            if let Some(ii_tid) = self.sema.core_trait_id("iter", "IntoIterator")
                                && let Some(item_ty) =
                                    self.sema.resolve_assoc_type(rpit_ret, Some(ii_tid), "Item")
                            {
                                return Some(item_ty);
                            }
                        }
                    }
                    if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur)
                        && !self.sema.types.is_unsized(*inner)
                    {
                        cur = *inner;
                        continue;
                    }
                    break;
                }
            }
        }
        let ity = self.quick_infer_expr_ty_ex(iter, default_nums)?;
        self.sema.vec_elem_ty(ity).or_else(|| {
            let is_ref = matches!(self.sema.types.get(ity), TypeKind::Ref { .. });
            let inner = self.sema.types.deref_inner(ity).unwrap_or(ity);
            let inner = self.sema.box_inner_ty(inner).unwrap_or(inner);
            match self.sema.types.get(inner) {
                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                    if is_ref {
                        Some(self.sema.types.intern_ref(false, *e))
                    } else {
                        Some(*e)
                    }
                }
                _ => self
                    .sema
                    .core_trait_id("iter", "IntoIterator")
                    .and_then(|tid| self.sema.resolve_assoc_type(ity, Some(tid), "Item")),
            }
        })
    }

    pub(super) fn quick_infer_expr_ty_ex(
        &mut self,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        if !default_nums {
            return self.quick_infer_expr_ty(expr);
        }
        match &expr.kind {
            ExprKind::IntLit { suffix: None, .. } => Some(TY_I32),
            ExprKind::FloatLit { suffix: None, .. } => Some(TY_F64),
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.quick_infer_expr_ty_ex(inner, true),
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                let it = self.quick_infer_expr_ty_ex(inner, true)?;
                Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, it))
            }
            ExprKind::Closure {
                is_move,
                params,
                ret,
                body,
                ..
            } => {
                if *is_move {
                    let mut pnames = Vec::new();
                    for p in params {
                        if let PatKind::Ident { name, .. } = &p.pat.kind {
                            pnames.push(name.as_str());
                        }
                    }
                    let captures_local = self.scopes.iter().any(|sc| {
                        sc.keys()
                            .any(|k| !pnames.contains(&k.as_str()) && expr_mentions_ident(body, k))
                    });
                    if captures_local {
                        return None;
                    }
                }
                let mut ptys = Vec::with_capacity(params.len());
                for p in params {
                    let pt = if let Some(te) = &p.ty {
                        if type_expr_has_infer(te) {
                            return None;
                        }
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()?
                    } else if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &p.pat.kind
                    {
                        self.scan_expr_for_var_hint(pname, body)?
                    } else {
                        return None;
                    };
                    ptys.push(pt);
                }
                let rty = match ret {
                    Some(rt) if !type_expr_has_infer(rt) => {
                        self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()?
                    }
                    _ => {
                        if matches!(
                            body.kind,
                            ExprKind::Panic { .. }
                                | ExprKind::Return { .. }
                                | ExprKind::Break { .. }
                                | ExprKind::Continue { .. }
                        ) {
                            return None;
                        }
                        if let Some(t) = self.quick_infer_expr_ty_ex(body, true) {
                            t
                        } else if expr_needs_inference_hint(body)
                            || self.expr_has_unbound_generic_ret(body)
                            || matches!(
                                &body.kind,
                                ExprKind::Block { block, .. } if block.tail.is_some()
                            )
                        {
                            return None;
                        } else {
                            TY_UNIT
                        }
                    }
                };
                Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: ptys,
                    ret: rty,
                    is_c_abi: false,
                    is_variadic: false,
                }))
            }
            ExprKind::Tuple(es) => {
                let mut tys = Vec::with_capacity(es.len());
                for e in es {
                    tys.push(self.quick_infer_expr_ty_ex(e, true)?);
                }
                Some(self.sema.types.intern_tuple(tys))
            }
            ExprKind::Array(es) => {
                let et = es
                    .iter()
                    .find_map(|e| self.quick_infer_expr_ty_ex(e, true))?;
                Some(self.sema.types.intern_array(et, es.len() as u64))
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => self.quick_infer_range_ty(
                start.as_deref(),
                end.as_deref(),
                *inclusive,
                true,
                expr.span,
            ),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(et) =
                        self.quick_infer_generic_enum_ctor(segs, args, true, expr.span)
                {
                    return Some(et);
                }
                self.quick_infer_expr_ty(expr)
            }
            _ => self.quick_infer_expr_ty(expr),
        }
    }

    fn quick_infer_range_ty(
        &mut self,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        default_nums: bool,
        span: Span,
    ) -> Option<TypeId> {
        let range_name = match (start.is_some(), end.is_some(), inclusive) {
            (true, true, false) => "Range",
            (true, true, true) => "RangeInclusive",
            (true, false, false) => "RangeFrom",
            (false, true, false) => "RangeTo",
            (false, true, true) => "RangeToInclusive",
            (false, false, false) => {
                return self.sema.resolve_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from("RangeFull"),
                    ],
                    self.mod_id,
                    None,
                );
            }
            _ => return None,
        };
        let elem = start
            .and_then(|e| self.quick_infer_expr_ty_ex(e, false))
            .or_else(|| end.and_then(|e| self.quick_infer_expr_ty_ex(e, false)))
            .or_else(|| {
                if default_nums {
                    start
                        .and_then(|e| self.quick_infer_expr_ty_ex(e, true))
                        .or_else(|| end.and_then(|e| self.quick_infer_expr_ty_ex(e, true)))
                } else {
                    None
                }
            })?;
        let rgid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("ops"),
                String::from(range_name),
            ],
            self.mod_id,
        )?;
        self.sema
            .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(elem)], span)
            .ok()
    }

    fn quick_infer_generic_enum_ctor(
        &mut self,
        segs: &[String],
        args: &[Expr],
        default_nums: bool,
        span: Span,
    ) -> Option<TypeId> {
        let (egid, vidx) = self
            .sema
            .resolve_generic_enum_variant_path(segs, self.mod_id)?;
        let tpl = self.sema.generic_types[egid.0 as usize].clone();
        let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind else {
            return None;
        };
        let vdecl = ed.variants.get(vidx)?;
        let StructKind::Tuple(tfs) = &vdecl.kind else {
            return None;
        };
        if tfs.len() != args.len() {
            return None;
        }
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        for (vf, a) in tfs.iter().zip(args.iter()) {
            let Some(at) = self.quick_infer_expr_ty_ex(a, default_nums) else {
                continue;
            };
            self.sema.unify_type_expr(
                &vf.ty,
                at,
                &tpl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
        }
        let (_, mono_args) = self
            .finalize_generic_bindings(
                &tpl.name,
                &tpl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                span,
            )
            .ok()?;
        self.sema
            .instantiate_generic_type_mono(egid, mono_args, span)
            .ok()
    }

    pub(in crate::rust::sema) fn quick_infer_expr_ty(&mut self, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::IntLit {
                suffix: Some(s), ..
            } => Some(self.sema.int_suffix_to_type(*s)),
            ExprKind::FloatLit {
                suffix: Some(FloatSuffix::F32),
                ..
            } => Some(TY_F32),
            ExprKind::FloatLit {
                suffix: Some(FloatSuffix::F64),
                ..
            } => Some(TY_F64),
            ExprKind::BoolLit(_) => Some(TY_BOOL),
            ExprKind::CharLit(_) => Some(TY_CHAR),
            ExprKind::ByteLit(_) => Some(TY_U8),
            ExprKind::ByteStrLit(b) => {
                let arr = self.sema.types.intern_array(TY_U8, b.len() as u64);
                Some(self.sema.types.intern_ref(false, arr))
            }
            ExprKind::StrLit(_) => Some(TY_STR_REF),
            ExprKind::Cast { expr: inner, ty } => {
                if !type_expr_has_infer(ty) {
                    return self.sema.resolve_type(ty, self.mod_id, self.self_ty).ok();
                }
                let src = self.quick_infer_expr_ty(inner)?;
                match &ty.kind {
                    TypeExprKind::Infer => Some(src),
                    TypeExprKind::Ptr { mutable, inner: pi }
                        if matches!(pi.kind, TypeExprKind::Infer) =>
                    {
                        let p = self.sema.types.deref_inner(src).unwrap_or(src);
                        Some(self.sema.types.intern_ptr(*mutable, p))
                    }
                    TypeExprKind::Ref { mutable, inner: ri }
                        if matches!(ri.kind, TypeExprKind::Infer) =>
                    {
                        let p = self.sema.types.deref_inner(src).unwrap_or(src);
                        Some(self.sema.types.intern_ref(*mutable, p))
                    }
                    _ => None,
                }
            }
            ExprKind::QualifiedPath {
                self_ty: qself,
                trait_path,
                item,
                ..
            } => {
                if !type_expr_has_infer(qself)
                    && let Ok(sty) = self.sema.resolve_type(qself, self.mod_id, self.self_ty)
                {
                    if trait_path.is_none() && self.sema.types.is_int(sty) {
                        match item.as_str() {
                            "BITS" => return Some(TY_U32),
                            "MIN" | "MAX" => return Some(sty),
                            _ => {}
                        }
                    }
                    if trait_path.is_none()
                        && let Some((_, t)) = self.sema.get_inherent_const(sty, item)
                    {
                        return Some(*t);
                    }
                    let req_tid = trait_path
                        .as_ref()
                        .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
                    if let Some((_, t)) = self
                        .sema
                        .resolve_trait_assoc_const(sty, req_tid, item, None)
                    {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => {
                if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() {
                    if let Some(opt_t) = self.hint_env.get(&segs[0]) {
                        return opt_t;
                    }
                    if let Some(t) = self.capturable_var_ty(&segs[0]) {
                        return Some(t);
                    }
                    if let Some((_, t)) = self.lookup_local_const(&segs[0]) {
                        return Some(t);
                    }
                }
                if let Some((_, t)) = self
                    .sema
                    .resolve_const_path(segs, self.mod_id, self.self_ty)
                {
                    return Some(t);
                }
                if segs.len() >= 2
                    && let Some(owner_ty) = self.sema.resolve_type_path(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                    && let Some((_, t)) = self.sema.resolve_trait_assoc_const(
                        owner_ty,
                        None,
                        segs.last().unwrap(),
                        None,
                    )
                {
                    return Some(t);
                }
                if let Some((_, t)) = self.sema.resolve_static_path(segs, self.mod_id) {
                    return Some(t);
                }
                if !parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.len() >= 2
                    && !parent_ty_args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                    && let Some(egid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    && let Ok(ety) = self.sema.instantiate_generic_type(
                        egid,
                        parent_ty_args,
                        self.mod_id,
                        self.self_ty,
                        expr.span,
                    )
                    && let Some(vname) = segs.last()
                    && matches!(
                        self.sema.types.get(ety),
                        TypeKind::Enum(et)
                            if et.variants.iter().any(|v| v.name == *vname && v.fields.is_empty())
                    )
                {
                    return Some(ety);
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some((ety, vidx)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                {
                    if let TypeKind::Enum(et) = self.sema.types.get(ety).clone()
                        && let Some(v) = et.variants.get(vidx)
                        && !v.fields.is_empty()
                    {
                        return Some(self.sema.types.intern_fn_ptr(FnPtrType {
                            params: v.fields.iter().map(|f| f.ty).collect(),
                            ret: ety,
                            is_c_abi: false,
                            is_variadic: false,
                        }));
                    }
                    return Some(ety);
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(sty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    && matches!(
                        self.sema.types.get(sty),
                        TypeKind::Struct(st) if st.fields.is_empty()
                    )
                {
                    return Some(sty);
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                {
                    if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                        self.sema.errors.push(e);
                    }
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    if sig.rpit_sig.is_none() {
                        return Some(self.sema.types.intern_fn_ptr(FnPtrType {
                            params: sig.params,
                            ret: sig.ret,
                            is_c_abi: sig.is_c_abi,
                            is_variadic: false,
                        }));
                    }
                }
                None
            }
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.quick_infer_expr_ty(inner),
            ExprKind::Unary {
                op:
                    op @ (UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut),
                expr: inner,
            } => {
                let it = self.quick_infer_expr_ty(inner)?;
                match op {
                    UnaryOp::AddrOf => Some(self.sema.types.intern_ref(false, it)),
                    UnaryOp::AddrOfMut => Some(self.sema.types.intern_ref(true, it)),
                    UnaryOp::RawAddrOfConst => Some(self.sema.types.intern_ptr(false, it)),
                    UnaryOp::RawAddrOfMut => Some(self.sema.types.intern_ptr(true, it)),
                    _ => None,
                }
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let it = self.quick_infer_expr_ty(inner)?;
                self.sema
                    .types
                    .deref_inner(it)
                    .or_else(|| self.sema.box_inner_ty(it))
                    .or_else(|| {
                        self.sema
                            .core_trait_id("ops", "Deref")
                            .and_then(|dtid| self.sema.resolve_assoc_type(it, Some(dtid), "Target"))
                    })
            }
            ExprKind::Closure {
                is_move,
                params,
                ret,
                body,
                ..
            } => {
                if *is_move {
                    let mut pnames = Vec::new();
                    for p in params {
                        if let PatKind::Ident { name, .. } = &p.pat.kind {
                            pnames.push(name.as_str());
                        }
                    }
                    let captures_local = self.scopes.iter().any(|sc| {
                        sc.keys()
                            .any(|k| !pnames.contains(&k.as_str()) && expr_mentions_ident(body, k))
                    });
                    if captures_local {
                        return None;
                    }
                }
                let mut ptys = Vec::with_capacity(params.len());
                for p in params {
                    let pt = if let Some(te) = &p.ty {
                        if type_expr_has_infer(te) {
                            return None;
                        }
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()?
                    } else if let PatKind::Ident {
                        name: pname,
                        subpat: None,
                        ..
                    } = &p.pat.kind
                    {
                        self.scan_expr_for_var_hint(pname, body)?
                    } else {
                        return None;
                    };
                    ptys.push(pt);
                }
                let rty = match ret {
                    Some(rt) if !type_expr_has_infer(rt) => {
                        self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()?
                    }
                    _ => {
                        if matches!(
                            body.kind,
                            ExprKind::Panic { .. }
                                | ExprKind::Return { .. }
                                | ExprKind::Break { .. }
                                | ExprKind::Continue { .. }
                        ) {
                            return None;
                        }
                        let mark = self.hint_env.len();
                        for (p, &pt) in params.iter().zip(ptys.iter()) {
                            self.push_pat_hint_bindings(&p.pat, pt, "");
                        }
                        let body_ty = self.quick_infer_expr_ty(body);
                        self.hint_env.truncate(mark);
                        if let Some(t) = body_ty {
                            t
                        } else if is_untyped_int_expr(body)
                            || is_untyped_float_expr(body)
                            || expr_needs_inference_hint(body)
                            || self.expr_has_unbound_generic_ret(body)
                            || matches!(
                                &body.kind,
                                ExprKind::Block { block, .. } if block.tail.is_some()
                            )
                        {
                            return None;
                        } else {
                            TY_UNIT
                        }
                    }
                };
                Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: ptys,
                    ret: rty,
                    is_c_abi: false,
                    is_variadic: false,
                }))
            }
            ExprKind::Tuple(es) => {
                let mut tys = Vec::with_capacity(es.len());
                for e in es {
                    tys.push(self.quick_infer_expr_ty(e)?);
                }
                Some(self.sema.types.intern_tuple(tys))
            }
            ExprKind::Array(es) => {
                let et = es.iter().find_map(|e| self.quick_infer_expr_ty(e))?;
                Some(self.sema.types.intern_array(et, es.len() as u64))
            }
            ExprKind::ArrayRepeat { value, count } => {
                let et = self.quick_infer_expr_ty(value)?;
                let (cv, _) = self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()?;
                let n = cv.as_i128()?;
                if n >= 0 {
                    Some(self.sema.types.intern_array(et, n as u64))
                } else {
                    None
                }
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => self.quick_infer_range_ty(
                start.as_deref(),
                end.as_deref(),
                *inclusive,
                false,
                expr.span,
            ),
            ExprKind::Index { base, index } => {
                let mut bt = self.quick_infer_expr_ty(base)?;
                let mut elem = None;
                for _ in 0..4 {
                    if let Some(vt) = self.sema.vec_elem_ty(bt) {
                        elem = Some(vt);
                        break;
                    }
                    if !matches!(index.kind, ExprKind::Range { .. })
                        && let Some((gid, margs)) = self.sema.mono_type_origin.get(&bt)
                        && matches!(
                            self.sema.generic_types[gid.0 as usize].name.as_str(),
                            "IndexVec" | "IndexSlice"
                        )
                        && let Some(MonoArg::Type(et)) = margs.get(1)
                    {
                        elem = Some(*et);
                        break;
                    }
                    if let Some(bin) = self.sema.box_inner_ty(bt) {
                        bt = bin;
                        continue;
                    }
                    if let Some(inner) = self.sema.types.deref_inner(bt) {
                        bt = inner;
                        continue;
                    }
                    if matches!(index.kind, ExprKind::Range { .. })
                        && (matches!(self.sema.types.get(bt), TypeKind::Str)
                            || self.sema.is_string_ty(bt))
                    {
                        return Some(TY_STR);
                    }
                    match self.sema.types.get(bt) {
                        TypeKind::Array { elem: e, .. } | TypeKind::Slice(e) => {
                            elem = Some(*e);
                            break;
                        }
                        _ => {}
                    }
                    if !matches!(index.kind, ExprKind::Range { .. })
                        && let Some(idx_tid) = self.sema.core_trait_id("ops", "Index")
                    {
                        if let Some(idx_ty) = self.quick_infer_expr_ty(index)
                            && let Some(out_ty) = self.sema.resolve_assoc_type_with_args(
                                bt,
                                Some(idx_tid),
                                &[idx_ty],
                                "Output",
                                &[],
                                self.mod_id,
                                self.self_ty,
                                expr.span,
                            )
                        {
                            return Some(out_ty);
                        }
                        if let Some(out_ty) =
                            self.sema.resolve_assoc_type(bt, Some(idx_tid), "Output")
                        {
                            return Some(out_ty);
                        }
                    }
                    if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some(target_ty) =
                            self.sema.resolve_assoc_type(bt, Some(deref_tid), "Target")
                        && target_ty != bt
                    {
                        bt = target_ty;
                        continue;
                    }
                    break;
                }
                let elem = elem?;
                if matches!(index.kind, ExprKind::Range { .. }) {
                    Some(self.sema.types.intern_slice(elem))
                } else {
                    Some(elem)
                }
            }
            ExprKind::StructLit {
                path,
                ty_args,
                fields,
                ..
            } => {
                if ty_args.is_empty()
                    && path.last().map(String::as_str) == Some("Pin")
                    && fields.len() == 1
                    && fields[0].0 == "pointer"
                    && let Some(inner_ref_ty) = self.quick_infer_expr_ty(&fields[0].1)
                    && let Some(pin_gid) = self.sema.core_pin_gid()
                    && let Ok(pty) = self.sema.instantiate_generic_type_mono(
                        pin_gid,
                        vec![MonoArg::Type(inner_ref_ty)],
                        expr.span,
                    )
                {
                    return Some(pty);
                }
                if !ty_args.is_empty()
                    && !ty_args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)))
                    && let Some(gid) = self.sema.resolve_generic_type_path(path, self.mod_id)
                    && let Ok(ty) = self.sema.instantiate_generic_type(
                        gid,
                        ty_args,
                        self.mod_id,
                        self.self_ty,
                        expr.span,
                    )
                {
                    return Some(ty);
                }
                if let Some(t) = self
                    .sema
                    .resolve_type_path(path, self.mod_id, self.self_ty)
                    .or_else(|| {
                        self.sema
                            .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                            .map(|(et, _)| et)
                    })
                {
                    return Some(t);
                }
                if ty_args.is_empty()
                    && let Some(sgid) = self.sema.resolve_generic_type_path(path, self.mod_id)
                {
                    let eff_gid = self.unwrap_generic_type_alias(sgid);
                    let tpl = self.sema.generic_types[eff_gid.0 as usize].clone();
                    if let GenericTypeKind::Struct(ref sd) = tpl.kind
                        && let StructKind::Named(ref nfs) = sd.kind
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (fname, fval) in fields {
                            if let Some(nf) = nfs.iter().find(|f| f.name == *fname)
                                && let Some(ft) = self.quick_infer_expr_ty(fval)
                            {
                                self.sema.unify_type_expr(
                                    &nf.ty,
                                    ft,
                                    &tpl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            expr.span,
                        ) && let Ok(sty) = self
                            .sema
                            .instantiate_generic_type_mono(eff_gid, margs, expr.span)
                        {
                            return Some(sty);
                        }
                    }
                }
                if ty_args.is_empty()
                    && let Some((egid, vidx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(path, self.mod_id)
                {
                    let tpl = self.sema.generic_types[egid.0 as usize].clone();
                    if let GenericTypeKind::Enum(ref edecl) = tpl.kind
                        && let Some(var) = edecl.variants.get(vidx)
                        && let StructKind::Named(ref nfs) = var.kind
                    {
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        for (fname, fval) in fields {
                            if let Some(nf) = nfs.iter().find(|f| f.name == *fname)
                                && let Some(ft) = self.quick_infer_expr_ty(fval)
                            {
                                self.sema.unify_type_expr(
                                    &nf.ty,
                                    ft,
                                    &tpl.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                            &tpl.name,
                            &tpl.generics,
                            &inf_t,
                            &inf_c,
                            tpl.mod_id,
                            expr.span,
                        ) && let Ok(ety) = self
                            .sema
                            .instantiate_generic_type_mono(egid, margs, expr.span)
                        {
                            return Some(ety);
                        }
                    }
                }
                None
            }
            ExprKind::Try(inner) => {
                let mut base = inner.as_ref();
                while let ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } = &base.kind
                    && matches!(method.as_str(), "map_err" | "ok_or" | "ok_or_else")
                    && args.len() == 1
                {
                    base = receiver;
                }
                if let ExprKind::MethodCall { method, args, .. } = &base.kind
                    && method == "map_or"
                    && args.len() == 2
                    && let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &args[0].kind
                    && cargs.len() == 1
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && matches!(segs.last().map(String::as_str), Some("Ok" | "Some"))
                    && let Some(t) = self.quick_infer_expr_ty(&cargs[0])
                {
                    return Some(t);
                }
                let it = self.quick_infer_expr_ty(base)?;
                if let TypeKind::Enum(et) = self.sema.types.get(it)
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                {
                    Some(v.fields[0].ty)
                } else if let Some(try_tid) = self.sema.core_trait_id("ops", "Try") {
                    self.sema.resolve_assoc_type(it, Some(try_tid), "Output")
                } else {
                    None
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let sty = self.quick_infer_expr_ty(scrutinee);
                let mut ok_ty: Option<TypeId> = None;
                let mut err_ty: Option<TypeId> = None;
                for a in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&a.pat, st, "");
                    } else {
                        self.push_pat_shadow_none(&a.pat, "");
                        fn push_quick_concrete_pat(
                            this: &mut BodyChecker<'_>,
                            pat: &Pat,
                            is_scrut_ref: Option<bool>,
                        ) {
                            match &pat.kind {
                                PatKind::TupleStruct { path, elems, .. } => {
                                    if let Some((enum_ty, _)) = this.sema.resolve_enum_variant_path(
                                        path,
                                        this.mod_id,
                                        this.self_ty,
                                    ) {
                                        let pat_ty = match is_scrut_ref {
                                            Some(m) => this.sema.types.intern_ref(m, enum_ty),
                                            None => enum_ty,
                                        };
                                        this.push_pat_hint_bindings(pat, pat_ty, "");
                                        return;
                                    }
                                    for el in elems {
                                        push_quick_concrete_pat(this, el, None);
                                    }
                                }
                                PatKind::Struct { path, fields, .. } => {
                                    if let Some((enum_ty, _)) = this.sema.resolve_enum_variant_path(
                                        path,
                                        this.mod_id,
                                        this.self_ty,
                                    ) {
                                        let pat_ty = match is_scrut_ref {
                                            Some(m) => this.sema.types.intern_ref(m, enum_ty),
                                            None => enum_ty,
                                        };
                                        this.push_pat_hint_bindings(pat, pat_ty, "");
                                        return;
                                    }
                                    for f in fields {
                                        push_quick_concrete_pat(this, &f.pat, None);
                                    }
                                }
                                PatKind::Tuple { elems, .. } => {
                                    for el in elems {
                                        push_quick_concrete_pat(this, el, None);
                                    }
                                }
                                PatKind::Ref { inner, .. } => {
                                    push_quick_concrete_pat(this, inner, None);
                                }
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        push_quick_concrete_pat(this, first, is_scrut_ref);
                                    }
                                }
                                _ => {}
                            }
                        }
                        let scrut_ref = match &scrutinee.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                ..
                            } => Some(false),
                            ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                ..
                            } => Some(true),
                            _ => None,
                        };
                        push_quick_concrete_pat(self, &a.pat, scrut_ref);
                    }
                    if let Some(g) = &a.guard {
                        self.push_cond_let_bindings(g, "");
                    }
                    let res = self.quick_infer_expr_ty(&a.body);
                    if res.is_none()
                        && let ExprKind::Call { callee, args } = &a.body.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        match segs.last().map(String::as_str) {
                            Some("Ok") if ok_ty.is_none() => {
                                ok_ty = self.quick_infer_expr_ty(&args[0]);
                            }
                            Some("Err") if err_ty.is_none() => {
                                err_ty = self.quick_infer_expr_ty(&args[0]);
                            }
                            _ => {}
                        }
                    }
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                if let (Some(ot), Some(et)) = (ok_ty, err_ty)
                    && let Some(rgid) = self.sema.core_result_gid()
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ot), MonoArg::Type(et)],
                        expr.span,
                    )
                {
                    return Some(rt);
                }
                None
            }
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOpKind::Eq
                | BinOpKind::Ne
                | BinOpKind::Lt
                | BinOpKind::Le
                | BinOpKind::Gt
                | BinOpKind::Ge
                | BinOpKind::LogAnd
                | BinOpKind::LogOr => Some(TY_BOOL),
                _ => {
                    let lt = self.quick_infer_expr_ty(lhs);
                    let rt = self.quick_infer_expr_ty(rhs);
                    if let Some(l) = lt
                        && !self.sema.types.is_numeric(l)
                        && l != TY_BOOL
                        && !self
                            .sema
                            .types
                            .deref_inner(l)
                            .is_some_and(|i| self.sema.types.is_numeric(i) || i == TY_BOOL)
                    {
                        let op_trait = match op {
                            BinOpKind::Add => Some("Add"),
                            BinOpKind::Sub => Some("Sub"),
                            BinOpKind::Mul => Some("Mul"),
                            BinOpKind::Div => Some("Div"),
                            BinOpKind::Rem => Some("Rem"),
                            BinOpKind::BitAnd => Some("BitAnd"),
                            BinOpKind::BitOr => Some("BitOr"),
                            BinOpKind::BitXor => Some("BitXor"),
                            BinOpKind::Shl => Some("Shl"),
                            BinOpKind::Shr => Some("Shr"),
                            _ => None,
                        };
                        if let Some(tn) = op_trait
                            && let Some(tid) = self.resolve_core_ops_trait(tn)
                        {
                            if let Some(r) = rt
                                && let Some(out) = self.sema.resolve_assoc_type_with_args(
                                    l,
                                    Some(tid),
                                    &[r],
                                    "Output",
                                    &[],
                                    self.mod_id,
                                    self.self_ty,
                                    expr.span,
                                )
                            {
                                return Some(out);
                            }
                            if let Some(out) = self.sema.resolve_assoc_type(l, Some(tid), "Output")
                            {
                                return Some(out);
                            }
                        }
                    }
                    let base = if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                        lt
                    } else {
                        lt.or(rt)
                    };
                    base.map(|t| {
                        self.sema
                            .types
                            .deref_inner(t)
                            .filter(|&inner| self.sema.types.is_numeric(inner))
                            .unwrap_or(t)
                    })
                }
            },
            ExprKind::Call { callee, args } => {
                if args.is_empty()
                    && let ExprKind::Closure {
                        params: cparams,
                        ret: cret,
                        body: cbody,
                        ..
                    } = &callee.kind
                    && cparams.is_empty()
                {
                    if let Some(rt) = cret.as_deref()
                        && !type_expr_has_infer(rt)
                        && let Ok(t) = self.sema.resolve_type(rt, self.mod_id, self.self_ty)
                    {
                        return Some(t);
                    }
                    if let Some(t) = self.quick_infer_expr_ty(cbody) {
                        return Some(t);
                    }
                    if let ExprKind::Block { block, .. } = &cbody.kind
                        && let Some(tail) = block.tail.as_deref()
                        && let ExprKind::Call {
                            callee: tc,
                            args: targs,
                        } = &tail.kind
                        && targs.len() == 1
                        && let ExprKind::Path {
                            segs: tsegs,
                            parent_ty_args: tpta,
                            ty_args: tta,
                        } = &tc.kind
                        && tpta.is_empty()
                        && tta.is_empty()
                        && tsegs.last().map(String::as_str) == Some("Ok")
                        && let Some(ok_ty) = self.quick_infer_expr_ty(&targs[0])
                        && let Some(rgid) = self.sema.core_result_gid()
                    {
                        let mut err_ty = None;
                        for st in &block.stmts {
                            if let StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind: ExprKind::Try(inner),
                                        ..
                                    },
                                ..
                            } = &st.kind
                                && let Some(it) = self.quick_infer_expr_ty(inner)
                                && let TypeKind::Enum(et) = self.sema.types.get(it)
                                && let Some(ev) = et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Err" && v.fields.len() == 1)
                            {
                                err_ty = Some(ev.fields[0].ty);
                                break;
                            }
                        }
                        if let Some(et) = err_ty
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(ok_ty), MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(rt);
                        }
                    }
                }
                if let Some(cty) = self.quick_infer_expr_ty(callee) {
                    let cinner = self.sema.types.deref_inner(cty).unwrap_or(cty);
                    if let TypeKind::FnPtr(fp) = self.sema.types.get(cinner) {
                        return Some(fp.ret);
                    }
                    if let Some(cinfo) = self.sema.closures.get(&cinner) {
                        return Some(cinfo.ret);
                    }
                }
                if let ExprKind::QualifiedPath {
                    self_ty: qself,
                    trait_path,
                    item,
                    ..
                } = &callee.kind
                    && !type_expr_has_infer(qself)
                    && let Ok(sty) = self.sema.resolve_type(qself, self.mod_id, self.self_ty)
                {
                    if trait_path.is_none() {
                        if matches!(item.as_str(), "from" | "default") {
                            return Some(sty);
                        }
                        if let Some(fid) = self.sema.get_inherent_method(sty, item) {
                            if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                                self.sema.errors.push(e);
                            }
                            return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                        }
                        if let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                            self.sema.find_generic_impl_method(sty, item)
                        {
                            let Some(ret_te) = &fdecl.ret else {
                                return Some(TY_UNIT);
                            };
                            if matches!(
                                &ret_te.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                            ) {
                                return Some(sty);
                            }
                            self.sema.push_subst(imp_subst);
                            let res = self.sema.resolve_type(ret_te, imp_mod, Some(sty)).ok();
                            self.sema.pop_subst();
                            if res.is_some() {
                                return res;
                            }
                        }
                    } else if let Some(tp) = trait_path
                        && let Some(tid) = self.sema.resolve_trait_path(tp, self.mod_id)
                        && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                            self.sema.find_trait_impl_method(sty, item, Some(tid))
                    {
                        let Some(ret_te) = &fdecl.ret else {
                            return Some(TY_UNIT);
                        };
                        if matches!(
                            &ret_te.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                        ) {
                            return Some(sty);
                        }
                        self.sema.push_subst(imp_subst);
                        let res = self.sema.resolve_type(ret_te, imp_mod, Some(sty)).ok();
                        self.sema.pop_subst();
                        if res.is_some() {
                            return res;
                        }
                    }
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                {
                    if parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && let Some(et) =
                            self.quick_infer_generic_enum_ctor(segs, args, false, expr.span)
                    {
                        return Some(et);
                    }
                    if parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && let Some((et, _)) =
                            self.sema
                                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    {
                        return Some(et);
                    }
                    if args.len() == 1
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs.last().map(String::as_str) == Some("Some")
                        && !is_untyped_int_expr(&args[0])
                        && !is_untyped_float_expr(&args[0])
                        && let Some(inner_t) = self.quick_infer_expr_ty(&args[0])
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(inner_t)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                    if segs.len() == 1
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && let Some(vty) = self
                            .hint_env
                            .get(&segs[0])
                            .flatten()
                            .or_else(|| self.capturable_var_ty(&segs[0]))
                    {
                        let mut inner_v = self.sema.types.deref_inner(vty).unwrap_or(vty);
                        if let Some(bin) = self.sema.box_inner_ty(inner_v) {
                            inner_v = bin;
                        }
                        if let Some(cinfo) = self.sema.closures.get(&inner_v) {
                            return Some(cinfo.ret);
                        }
                        if let TypeKind::FnPtr(fp) = self.sema.types.get(inner_v) {
                            return Some(fp.ret);
                        }
                        if let TypeKind::DynTrait(dt) = self.sema.types.get(inner_v)
                            && let Some((_, r)) = dt.fn_sig
                        {
                            return Some(r);
                        }
                    }
                    if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
                        if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                            self.sema.errors.push(e);
                        }
                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                    }
                    if let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id) {
                        return Some(self.sema.extern_fns[eid.0 as usize].ret);
                    }
                    if segs.last().map(String::as_str) == Some("replace")
                        && args.len() == 2
                        && let Some(src_ty) = self.quick_infer_expr_ty(&args[1])
                    {
                        return Some(src_ty);
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                        if let Some(ret_te) = &tpl.decl.ret
                            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                        {
                            let mut inf_types = BTreeMap::new();
                            let mut inf_consts = BTreeMap::new();
                            for (gp, ga) in tpl.decl.generics.iter().zip(ty_args.iter()) {
                                match (gp, ga) {
                                    (GenericParam::Type { name, .. }, GenericArg::Type(te))
                                        if !type_expr_has_infer(te) =>
                                    {
                                        if let Ok(t) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                        {
                                            inf_types.insert(name.clone(), t);
                                        }
                                    }
                                    (
                                        GenericParam::Const { name, ty, .. },
                                        GenericArg::Const(ce),
                                    ) => {
                                        if let Ok(cty) =
                                            self.sema.resolve_type(ty, tpl.mod_id, None)
                                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                ce,
                                                Some(cty),
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(v) = cv.as_i128()
                                        {
                                            inf_consts.insert(name.clone(), (v, cty));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            let typed_params: Vec<&TypeExpr> = tpl
                                .decl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(a) {
                                    self.sema.unify_type_expr(
                                        pte,
                                        at,
                                        &tpl.decl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            if let Some(rt) = self.try_resolve_under(
                                ret_te,
                                tpl.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            ) {
                                return Some(rt);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("from_raw")
                        && args.len() == 1
                        && segs[segs.len() - 2] == "Box"
                        && let Some(bgid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let Some(pty) = self.quick_infer_expr_ty(&args[0])
                        && let TypeKind::Ptr { inner, .. } = *self.sema.types.get(pty)
                        && let Ok(bty) = self.sema.instantiate_generic_type_mono(
                            bgid,
                            vec![MonoArg::Type(inner)],
                            expr.span,
                        )
                    {
                        return Some(bty);
                    }
                    if let Some(st_ty) =
                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    {
                        return Some(st_ty);
                    }
                    if segs.len() >= 2
                        && let Some(recv_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                    {
                        let mname = segs.last().unwrap();
                        if let Some(fid) = self.sema.get_inherent_method(recv_ty, mname) {
                            return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                        }
                        if let Some((_idx, imp_subst, fdecl, _attrs, fn_mod, _file)) = self
                            .sema
                            .find_generic_impl_method(recv_ty, mname)
                            .or_else(|| {
                                (args.len() == 1)
                                    .then(|| self.quick_infer_expr_ty(&args[0]))
                                    .flatten()
                                    .and_then(|aty| {
                                        self.sema.find_trait_impl_method_with_trait_args(
                                            recv_ty,
                                            mname,
                                            None,
                                            &[aty],
                                        )
                                    })
                            })
                            .or_else(|| self.sema.find_trait_impl_method(recv_ty, mname, None))
                        {
                            if let Some(ref ret_te) = fdecl.ret {
                                let mut inf_types = BTreeMap::new();
                                let mut inf_consts = BTreeMap::new();
                                if !fdecl.generics.is_empty() {
                                    for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                                        if let (
                                            GenericParam::Type { name, .. },
                                            GenericArg::Type(p_te),
                                        ) = (gp, ga)
                                            && !type_expr_has_infer(p_te)
                                            && let Ok(cty) = self.sema.resolve_type(
                                                p_te,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            inf_types.insert(name.clone(), cty);
                                        }
                                    }
                                    let typed_params: Vec<&TypeExpr> = fdecl
                                        .params
                                        .iter()
                                        .filter_map(|p| match p {
                                            FnParam::Typed { pat, ty, .. }
                                                if !matches!(
                                                    &pat.kind,
                                                    PatKind::Ident { name, .. } if name == "self"
                                                ) =>
                                            {
                                                Some(ty)
                                            }
                                            _ => None,
                                        })
                                        .collect();
                                    for (a, pte) in args.iter().zip(typed_params.iter()) {
                                        if let Some(at) = self.quick_infer_expr_ty(a) {
                                            self.sema.unify_type_expr(
                                                pte,
                                                at,
                                                &fdecl.generics,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                fn_mod,
                                                Some(recv_ty),
                                            );
                                        }
                                    }
                                }
                                if let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    fn_mod,
                                    Some(recv_ty),
                                    Some(&imp_subst),
                                    &inf_types,
                                    &inf_consts,
                                ) {
                                    return Some(rt);
                                }
                            } else if fdecl.generics.is_empty() {
                                return Some(TY_UNIT);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && parent_ty_args.is_empty()
                        && let Some(tid) = self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let mname = segs.last().unwrap();
                        let tr = self.sema.traits[tid.0 as usize].clone();
                        if let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                            TraitItem::Fn(f) if f.name == *mname => Some(f),
                            _ => None,
                        }) {
                            let self_arg_ty = args
                                .first()
                                .and_then(|a| self.quick_infer_expr_ty(a))
                                .map(|t| self.sema.types.deref_inner(t).unwrap_or(t));
                            if let Some(ref ret_te) = fdecl.ret {
                                if let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    tr.mod_id,
                                    self_arg_ty,
                                    None,
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) {
                                    return Some(rt);
                                }
                            } else if fdecl.generics.is_empty() {
                                return Some(TY_UNIT);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let ugid = self.unwrap_generic_type_alias(gid)
                        && ty_args.is_empty()
                        && let fn_name = segs.last().unwrap()
                        && self
                            .sema
                            .find_generic_impl_for_type_template(gid, fn_name)
                            .is_none()
                        && (ugid == gid
                            || self
                                .sema
                                .find_generic_impl_for_type_template(ugid, fn_name)
                                .is_none())
                    {
                        let matching_fids: Vec<_> = self
                            .sema
                            .inherent_methods_by_name
                            .get(fn_name)
                            .map(|list| {
                                list.iter()
                                    .filter_map(|&(ty_id, fid)| {
                                        if self
                                            .sema
                                            .mono_type_origin
                                            .get(&ty_id)
                                            .is_some_and(|(og, _)| *og == ugid || *og == gid)
                                            && self.sema.fn_sigs[fid.0 as usize].params.len()
                                                == args.len()
                                        {
                                            Some(fid)
                                        } else {
                                            None
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        if matching_fids.len() == 1 {
                            return Some(self.sema.fn_sigs[matching_fids[0].0 as usize].ret);
                        }
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && let ugid = self.unwrap_generic_type_alias(gid)
                        && let Some((matched_via_ugid, imp, fdecl)) = {
                            self.sema.sync_generic_impl_index();
                            let fn_name = segs.last().unwrap();
                            self.sema
                                .find_generic_impl_for_type_template(gid, fn_name)
                                .map(|(_, imp, fdecl, _)| (false, imp, fdecl))
                                .or_else(|| {
                                    (ugid != gid)
                                        .then(|| {
                                            self.sema
                                                .find_generic_impl_for_type_template(ugid, fn_name)
                                                .map(|(_, imp, fdecl, _)| (true, imp, fdecl))
                                        })
                                        .flatten()
                                })
                        }
                        && let Some(ret_te) = &fdecl.ret
                    {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        if matched_via_ugid
                            && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                        {
                            let raw_tpl = self.sema.generic_types[gid.0 as usize].clone();
                            if let GenericTypeKind::Alias(TypeExpr {
                                kind: TypeExprKind::Path { args: aargs, .. },
                                ..
                            }) = &raw_tpl.kind
                            {
                                for (ta, aa) in targs.iter().zip(aargs.iter()) {
                                    if let (GenericArg::Type(t_te), GenericArg::Type(a_te)) =
                                        (ta, aa)
                                        && !type_expr_has_infer(a_te)
                                        && let Ok(cty) =
                                            self.sema.resolve_type(a_te, raw_tpl.mod_id, None)
                                    {
                                        self.sema.unify_type_expr(
                                            t_te,
                                            cty,
                                            &imp.block.generics,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp.mod_id,
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                        if !parent_ty_args.is_empty()
                            && let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind
                        {
                            for (ta, pa) in targs.iter().zip(parent_ty_args.iter()) {
                                match (ta, pa) {
                                    (GenericArg::Type(t_te), GenericArg::Type(p_te))
                                        if !type_expr_has_infer(p_te) =>
                                    {
                                        if let Ok(cty) =
                                            self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                        {
                                            self.sema.unify_type_expr(
                                                t_te,
                                                cty,
                                                &imp.block.generics,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                    (GenericArg::Const(t_ce), GenericArg::Const(p_ce)) => {
                                        if let ExprKind::Path { segs: csegs, .. } = &t_ce.kind
                                            && csegs.len() == 1
                                            && let Ok((cv, cty)) = self.sema.eval_const_expr(
                                                p_ce,
                                                None,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(iv) = cv.as_i128()
                                        {
                                            inf_consts.insert(csegs[0].clone(), (iv, cty));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if !ty_args.is_empty() {
                            for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                                match (gp, ga) {
                                    (GenericParam::Type { name, .. }, GenericArg::Type(p_te))
                                        if !type_expr_has_infer(p_te) =>
                                    {
                                        if let Ok(cty) =
                                            self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                        {
                                            inf_types.insert(name.clone(), cty);
                                        }
                                    }
                                    (GenericParam::Const { name, .. }, GenericArg::Const(p_ce)) => {
                                        if let Ok((cv, cty)) = self.sema.eval_const_expr(
                                            p_ce,
                                            None,
                                            self.mod_id,
                                            self.self_ty,
                                        ) && let Some(iv) = cv.as_i128()
                                        {
                                            inf_consts.insert(name.clone(), (iv, cty));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if let Some(at) = self.quick_infer_expr_ty(a) {
                                self.sema.unify_type_expr(
                                    pte,
                                    at,
                                    &imp.block.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    None,
                                );
                                let (p_inner_te, at_inner) = match &pte.kind {
                                    TypeExprKind::Ref { inner, .. } => (
                                        inner.as_ref(),
                                        self.sema.types.deref_inner(at).unwrap_or(at),
                                    ),
                                    _ => (*pte, at),
                                };
                                if let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &p_inner_te.kind
                                    && psegs.len() == 1
                                    && pargs.is_empty()
                                {
                                    let abounds: Vec<(Vec<String>, String, TypeExpr)> = fdecl
                                        .generics
                                        .iter()
                                        .find_map(|gp| match gp {
                                            GenericParam::Type {
                                                name, assoc_bounds, ..
                                            } if name == &psegs[0] => Some(assoc_bounds.clone()),
                                            _ => None,
                                        })
                                        .unwrap_or_default();
                                    for (tp, an, ate) in &abounds {
                                        let tid_opt = if an == "Item"
                                            && matches!(
                                                tp.last().map(String::as_str),
                                                Some("IntoIterator" | "Iterator")
                                            ) {
                                            self.sema.core_trait_id("iter", "IntoIterator").or_else(
                                                || self.sema.core_trait_id("iter", "Iterator"),
                                            )
                                        } else {
                                            self.sema.resolve_trait_path(tp, imp.mod_id)
                                        };
                                        let resolved_assoc = tid_opt
                                            .and_then(|tid| {
                                                self.sema.resolve_assoc_type(
                                                    at_inner,
                                                    Some(tid),
                                                    an,
                                                )
                                            })
                                            .or_else(|| {
                                                self.sema.resolve_assoc_type(at_inner, None, an)
                                            })
                                            .or_else(|| {
                                                (an == "Item").then(|| {
                                                    self.sema
                                                        .core_trait_id("iter", "Iterator")
                                                        .and_then(|it| {
                                                            self.sema.resolve_assoc_type(
                                                                at_inner,
                                                                Some(it),
                                                                "Item",
                                                            )
                                                        })
                                                })?
                                            });
                                        if let Some(assoc_ty) = resolved_assoc {
                                            self.sema.unify_type_expr(
                                                ate,
                                                assoc_ty,
                                                &imp.block.generics,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        let ret_replaced =
                            super::ast_util::replace_self_type_expr(ret_te, &imp.block.target);
                        if let Some(rt) = self.try_resolve_under(
                            &ret_replaced,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        ) {
                            return Some(rt);
                        }
                    }
                    if !args.is_empty()
                        && let Some(sgid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                    {
                        let stpl = self.sema.generic_types[sgid.0 as usize].clone();
                        if let GenericTypeKind::Struct(sd) = &stpl.kind
                            && let StructKind::Tuple(tfields) = &sd.kind
                            && tfields.len() == args.len()
                        {
                            let mut inf_types = BTreeMap::new();
                            let mut inf_consts = BTreeMap::new();
                            for (gp, ga) in stpl.generics.iter().zip(ty_args.iter()) {
                                if let (GenericParam::Type { name, .. }, GenericArg::Type(p_te)) =
                                    (gp, ga)
                                    && !type_expr_has_infer(p_te)
                                    && let Ok(cty) =
                                        self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                {
                                    inf_types.insert(name.clone(), cty);
                                }
                            }
                            for (a, tf) in args.iter().zip(tfields.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(a) {
                                    self.sema.unify_type_expr(
                                        &tf.ty,
                                        at,
                                        &stpl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        stpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            let mut margs = Vec::with_capacity(stpl.generics.len());
                            let mut ok = true;
                            for gp in &stpl.generics {
                                match gp {
                                    GenericParam::Type { name, default, .. } => {
                                        if let Some(&ty) = inf_types.get(name) {
                                            margs.push(MonoArg::Type(ty));
                                        } else if let Some(dte) = default
                                            && let Some(dty) = self.try_resolve_under(
                                                dte,
                                                stpl.mod_id,
                                                None,
                                                None,
                                                &inf_types,
                                                &inf_consts,
                                            )
                                        {
                                            margs.push(MonoArg::Type(dty));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericParam::Const { name, .. } => {
                                        if let Some(&(cv, _)) = inf_consts.get(name) {
                                            margs.push(MonoArg::Const(cv));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                            if ok
                                && let Ok(sty) = self
                                    .sema
                                    .instantiate_generic_type_mono(sgid, margs, expr.span)
                            {
                                return Some(sty);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("Owned")
                        && args.len() == 1
                        && let Some(cow_gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && self.sema.generic_types[cow_gid.0 as usize].name == "Cow"
                        && let Some(at) = self.quick_infer_expr_ty(&args[0])
                        && self.sema.is_string_ty(at)
                        && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                            cow_gid,
                            vec![MonoArg::Type(TY_STR)],
                            expr.span,
                        )
                    {
                        return Some(ct);
                    }
                    if segs.len() >= 2
                        && let Some(et_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && matches!(self.sema.types.get(et_ty), TypeKind::Enum(_))
                    {
                        return Some(et_ty);
                    }
                    if segs.len() >= 2
                        && !args.is_empty()
                        && let Some((egid, v_idx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                        && Some(egid) != self.sema.core_option_gid()
                        && Some(egid) != self.sema.core_result_gid()
                    {
                        let etpl = self.sema.generic_types[egid.0 as usize].clone();
                        if let GenericTypeKind::Enum(ed) = &etpl.kind
                            && let Some(v) = ed.variants.get(v_idx)
                            && let StructKind::Tuple(tfields) = &v.kind
                            && tfields.len() == args.len()
                        {
                            let mut inf_types = BTreeMap::new();
                            let mut inf_consts = BTreeMap::new();
                            for (gp, ga) in etpl.generics.iter().zip(parent_ty_args.iter()) {
                                if let (GenericParam::Type { name, .. }, GenericArg::Type(p_te)) =
                                    (gp, ga)
                                    && !type_expr_has_infer(p_te)
                                    && let Ok(cty) =
                                        self.sema.resolve_type(p_te, self.mod_id, self.self_ty)
                                {
                                    inf_types.insert(name.clone(), cty);
                                }
                            }
                            for (a, tf) in args.iter().zip(tfields.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(a) {
                                    self.sema.unify_type_expr(
                                        &tf.ty,
                                        at,
                                        &etpl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        etpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            let mut margs = Vec::with_capacity(etpl.generics.len());
                            let mut ok = true;
                            for gp in &etpl.generics {
                                match gp {
                                    GenericParam::Type { name, default, .. } => {
                                        if let Some(&t) = inf_types.get(name) {
                                            margs.push(MonoArg::Type(t));
                                        } else if let Some(def_te) = default
                                            && let Some(dt) = self.try_resolve_under(
                                                def_te,
                                                etpl.mod_id,
                                                None,
                                                None,
                                                &inf_types,
                                                &inf_consts,
                                            )
                                        {
                                            margs.push(MonoArg::Type(dt));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericParam::Const { name, .. } => {
                                        if let Some(&(v, _)) = inf_consts.get(name) {
                                            margs.push(MonoArg::Const(v));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                            if ok
                                && let Ok(inst_ty) = self
                                    .sema
                                    .instantiate_generic_type_mono(egid, margs, expr.span)
                            {
                                return Some(inst_ty);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("try_from")
                        && args.len() == 1
                        && let Some(dst_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(dst_ty), MonoArg::Type(TY_UNIT)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("from")
                        && args.len() == 1
                        && let Some(dst_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                    {
                        return Some(dst_ty);
                    }
                    if segs.len() >= 2
                        && segs[segs.len() - 2] == "String"
                        && matches!(
                            segs.last().map(String::as_str),
                            Some("new" | "from" | "with_capacity")
                        )
                    {
                        return self.sema.core_string_ty();
                    }
                    if segs.last().map(String::as_str) == Some("Ready")
                        && args.len() == 1
                        && let Some(pgid) = self.sema.core_poll_gid()
                        && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                        && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(aty)],
                            expr.span,
                        )
                    {
                        return Some(pt);
                    }
                    if matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                        && args.len() == 1
                        && parent_ty_args.len() == 2
                        && let Some(rgid) = self.sema.core_result_gid()
                    {
                        let is_ok = segs.last().map(String::as_str) == Some("Ok");
                        let mut resolve_slot =
                            |ga: &GenericArg, from_arg: bool| -> Option<TypeId> {
                                match ga {
                                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    }
                                    GenericArg::Type(_) if from_arg => {
                                        self.quick_infer_expr_ty(&args[0])
                                    }
                                    _ => None,
                                }
                            };
                        if let (Some(ok_t), Some(err_t)) = (
                            resolve_slot(&parent_ty_args[0], is_ok),
                            resolve_slot(&parent_ty_args[1], !is_ok),
                        ) && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ok_t), MonoArg::Type(err_t)],
                            expr.span,
                        ) {
                            return Some(rt);
                        }
                    }
                    if segs.last().map(String::as_str) == Some("Some")
                        && args.len() == 1
                        && let Some(ogid) = self.sema.core_option_gid()
                        && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(aty)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("new")
                        && args.len() == 1
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                        && {
                            let ugid = self.unwrap_generic_type_alias(gid);
                            self.sema.sync_generic_impl_index();
                            self.sema
                                .find_generic_impl_for_type_template(gid, "new")
                                .is_none()
                                && self
                                    .sema
                                    .find_generic_impl_for_type_template(ugid, "new")
                                    .is_none()
                        }
                    {
                        let aty = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                            if is_untyped_int_expr(&args[0]) {
                                Some(TY_I32)
                            } else if is_untyped_float_expr(&args[0]) {
                                Some(TY_F64)
                            } else {
                                None
                            }
                        })?;
                        return self
                            .sema
                            .instantiate_generic_type_mono(gid, vec![MonoArg::Type(aty)], expr.span)
                            .ok();
                    }
                    if segs.len() == 1
                        && segs[0] == "Some"
                        && args.len() == 1
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        let aty = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                            if is_untyped_int_expr(&args[0]) {
                                Some(TY_I32)
                            } else if is_untyped_float_expr(&args[0]) {
                                Some(TY_F64)
                            } else {
                                None
                            }
                        })?;
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(aty)],
                                expr.span,
                            )
                            .ok();
                    }
                }
                if let Some(cty) = self.quick_infer_expr_ty(callee) {
                    if let TypeKind::FnPtr(fp) = self.sema.types.get(cty) {
                        return Some(fp.ret);
                    }
                    if let Some(ci) = self.sema.closures.get(&cty) {
                        return Some(ci.ret);
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } => {
                if matches!(method.as_str(), "len_utf8" | "len_utf16" | "count") && args.is_empty()
                {
                    return Some(TY_USIZE);
                }
                if method == "unwrap_or"
                    && args.len() == 1
                    && !is_untyped_int_expr(&args[0])
                    && !is_untyped_float_expr(&args[0])
                    && let Some(dt) = self.quick_infer_expr_ty(&args[0])
                    && !self.sema.types.is_unsized(dt)
                {
                    return Some(dt);
                }
                if method == "len" && args.is_empty() {
                    if let Some(rty) = self.quick_infer_expr_ty(receiver) {
                        let mut cur = rty;
                        loop {
                            if let Some(fid) = self.sema.get_inherent_method(cur, method)
                                && self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                            {
                                return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                            }
                            if let Some(next) = self.sema.types.deref_inner(cur)
                                && next != cur
                            {
                                cur = next;
                            } else {
                                break;
                            }
                        }
                    }
                    return Some(TY_USIZE);
                }
                if method == "count" && args.is_empty() && ty_args.is_empty() {
                    if let Some(rty) = self.quick_infer_expr_ty(receiver) {
                        let mut cur = rty;
                        loop {
                            if let Some(fid) = self.sema.get_inherent_method(cur, method)
                                && self.sema.fn_sigs[fid.0 as usize].self_param.is_some()
                            {
                                return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                            }
                            if let Some(next) = self.sema.types.deref_inner(cur)
                                && next != cur
                            {
                                cur = next;
                            } else {
                                break;
                            }
                        }
                    }
                    return Some(TY_USIZE);
                }
                if method == "unwrap_or"
                    && args.len() == 1
                    && ty_args.is_empty()
                    && !is_untyped_int_expr(&args[0])
                    && !is_untyped_float_expr(&args[0])
                    && let Some(vt) = self.quick_infer_expr_ty(&args[0])
                    && vt != TY_NEVER
                {
                    return Some(vt);
                }
                if method == "unwrap_or_else"
                    && args.len() == 1
                    && ty_args.is_empty()
                    && let ExprKind::Closure {
                        params: cparams,
                        body,
                        ..
                    } = &args[0].kind
                    && !is_untyped_int_expr(body)
                    && !is_untyped_float_expr(body)
                {
                    let mark = self.hint_env.len();
                    for cp in cparams {
                        let mut pnames = alloc::collections::BTreeSet::new();
                        super::super::closures::collect_pat_bindings(&cp.pat, &mut pnames);
                        for pn in pnames {
                            self.hint_env.push((pn, None));
                        }
                    }
                    let vt = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    if let Some(vt) = vt
                        && vt != TY_NEVER
                    {
                        return Some(vt);
                    }
                }
                if matches!(method.as_str(), "sum" | "product")
                    && args.is_empty()
                    && ty_args.len() == 1
                    && let GenericArg::Type(te) = &ty_args[0]
                    && !type_expr_has_infer(te)
                    && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                {
                    return Some(t);
                }
                if method == "cast"
                    && args.is_empty()
                    && ty_args.len() == 1
                    && let GenericArg::Type(te) = &ty_args[0]
                    && !type_expr_has_infer(te)
                    && let Ok(target) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    && let TypeKind::Ptr { mutable, .. } = *self.sema.types.get(rty)
                {
                    return Some(self.sema.types.intern_ptr(mutable, target));
                }
                if matches!(method.as_str(), "as_deref" | "as_deref_mut")
                    && args.is_empty()
                    && ty_args.is_empty()
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    && let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty)
                    && let Some((ogid, omargs)) = self.sema.mono_type_origin.get(&base_rty).cloned()
                    && Some(ogid) == self.sema.core_option_gid()
                    && let Some(MonoArg::Type(inner_t)) = omargs.first()
                    && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                    && let Some(target_t) =
                        self.sema
                            .resolve_assoc_type(*inner_t, Some(deref_tid), "Target")
                {
                    let ref_t = self
                        .sema
                        .types
                        .intern_ref(method == "as_deref_mut", target_t);
                    if let Ok(opt_t) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(ref_t)],
                        expr.span,
                    ) {
                        return Some(opt_t);
                    }
                }
                if method == "into"
                    && args.is_empty()
                    && ty_args.is_empty()
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    && let Some(into_tid) = self.sema.core_trait_id("convert", "Into")
                    && let Some(env) = self.sema.subst_stack.last()
                {
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    for (gp_name, &gp_ty) in &env.types {
                        if gp_ty == rty
                            && let Some(bounds) = env.trait_bound_args.get(gp_name)
                        {
                            for (btid, bargs) in bounds {
                                if *btid == into_tid && bargs.len() == 1 {
                                    if uniq.is_some_and(|prev| prev != bargs[0]) {
                                        multi = true;
                                        break;
                                    }
                                    uniq = Some(bargs[0]);
                                }
                            }
                        }
                        if multi {
                            break;
                        }
                    }
                    if !multi && let Some(target_ty) = uniq {
                        return Some(target_ty);
                    }
                }
                if method == "is_empty" || method == "is_some" || method == "is_none" {
                    return Some(TY_BOOL);
                }
                if args.len() == 1
                    && matches!(
                        method.as_str(),
                        "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "checked_div"
                            | "checked_rem"
                            | "checked_shl"
                            | "checked_shr"
                            | "checked_add_signed"
                            | "checked_add_unsigned"
                            | "checked_sub_unsigned"
                    )
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    && self.sema.types.is_int(rty)
                    && let Some(ogid) = self.sema.core_option_gid()
                    && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(rty)],
                        expr.span,
                    )
                {
                    return Some(opt_ty);
                }
                if method == "to_string" {
                    return self.sema.core_string_ty();
                }
                if method == "as_str" {
                    return Some(TY_STR_REF);
                }
                if method == "as_bytes" && args.is_empty() {
                    let sl = self.sema.types.intern_slice(TY_U8);
                    return Some(self.sema.types.intern_ref(false, sl));
                }
                if matches!(method.as_str(), "as_ptr" | "as_mut_ptr")
                    && args.is_empty()
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let elem =
                        self.sema
                            .vec_elem_ty(inner)
                            .or_else(|| match self.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                                TypeKind::Str => Some(TY_U8),
                                _ => None,
                            });
                    if let Some(e) = elem {
                        return Some(self.sema.types.intern_ptr(method == "as_mut_ptr", e));
                    }
                }
                if method == "map_or" && args.len() == 2 {
                    return self.quick_infer_expr_ty(&args[0]);
                }
                if matches!(method.as_str(), "split_once" | "rsplit_once")
                    && args.len() == 1
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    let pair = self.sema.types.intern_tuple(vec![TY_STR_REF, TY_STR_REF]);
                    if let Ok(opt) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(pair)],
                        expr.span,
                    ) {
                        return Some(opt);
                    }
                }
                if method == "collect"
                    && args.is_empty()
                    && ty_args.len() == 1
                    && let GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Path { segs, args: pa },
                        ..
                    }) = &ty_args[0]
                    && pa.len() == 1
                    && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
                    && !matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                    && let Some(elem) = self.infer_for_iter_elem_ty(receiver, false)
                    && let Ok(cty) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(elem)],
                        expr.span,
                    )
                {
                    return Some(cty);
                }
                if method == "clone" && args.is_empty() {
                    let mut rty = self.quick_infer_expr_ty(receiver)?;
                    if let Some(inner) = self.sema.types.deref_inner(rty)
                        && !self.sema.types.is_unsized(inner)
                        && (self
                            .sema
                            .find_trait_impl_method(inner, "clone", None)
                            .is_some()
                            || !self.sema.type_needs_drop(inner))
                    {
                        rty = inner;
                    } else {
                        let mut cur = rty;
                        while let TypeKind::Ref { inner, .. } = self.sema.types.get(cur) {
                            cur = *inner;
                        }
                        if let Some(clone_tid) = self.sema.core_trait_id("clone", "Clone")
                            && !self.sema.type_implements_trait(cur, clone_tid)
                            && self.sema.type_needs_drop(cur)
                            && let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        {
                            let mut hop = cur;
                            for _ in 0..4 {
                                let Some(dt) =
                                    self.sema.resolve_assoc_type(hop, Some(deref_tid), "Target")
                                else {
                                    break;
                                };
                                if dt == hop {
                                    break;
                                }
                                if !self.sema.types.is_unsized(dt)
                                    && (self.sema.type_implements_trait(dt, clone_tid)
                                        || !self.sema.type_needs_drop(dt))
                                {
                                    rty = dt;
                                    break;
                                }
                                hop = dt;
                            }
                        }
                    }
                    return Some(rty);
                }
                if method == "into_iter"
                    && args.is_empty()
                    && super::ast_util::is_bare_none_path(receiver)
                    && let Some(item_ty) = self.rpit_iter_item
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&opt_mod) = self.sema.modules[cm].submodules.get("option")
                    && let Some(&igid) = self.sema.modules[opt_mod].generic_types.get("IntoIter")
                    && let Ok(ity) = self.sema.instantiate_generic_type_mono(
                        igid,
                        vec![MonoArg::Type(item_ty)],
                        expr.span,
                    )
                {
                    return Some(ity);
                }
                if method == "to_owned" && args.is_empty() {
                    let rty = self.quick_infer_expr_ty(receiver)?;
                    if self.sema.types.is_str_ref(rty) {
                        return self.sema.core_string_ty();
                    }
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    if let Some(to_owned_tid) = self.sema.core_trait_id("borrow", "ToOwned")
                        && let Some(owned) =
                            self.sema
                                .resolve_assoc_type(inner, Some(to_owned_tid), "Owned")
                    {
                        return Some(owned);
                    }
                    if let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(elem)],
                            expr.span,
                        )
                    {
                        return Some(vt);
                    }
                    return Some(inner);
                }
                if matches!(
                    method.as_str(),
                    "unwrap"
                        | "expect"
                        | "unwrap_unchecked"
                        | "unwrap_or_default"
                        | "unwrap_or_else"
                ) {
                    let mut base = receiver.as_ref();
                    while let ExprKind::MethodCall {
                        receiver: r2,
                        method: m2,
                        args: a2,
                        ..
                    } = &base.kind
                        && m2 == "map_err"
                        && a2.len() == 1
                    {
                        base = r2;
                    }
                    let rty = self.quick_infer_expr_ty(base)?;
                    if let TypeKind::Enum(et) = self.sema.types.get(rty)
                        && let Some(v) = et
                            .variants
                            .iter()
                            .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                    {
                        return Some(v.fields[0].ty);
                    }
                }
                if matches!(
                    method.as_str(),
                    "to_le_bytes" | "to_be_bytes" | "to_ne_bytes"
                ) && args.is_empty()
                {
                    if let Some(rty) = self.quick_infer_expr_ty(receiver) {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        if self.sema.types.is_int(inner) || self.sema.types.is_float(inner) {
                            let sz = self.sema.types.size_of(inner);
                            return Some(self.sema.types.intern_array(TY_U8, sz));
                        }
                    }
                    return Some(self.sema.types.intern_slice(TY_U8));
                }
                if matches!(
                    method.as_str(),
                    "trim"
                        | "trim_start"
                        | "trim_end"
                        | "trim_matches"
                        | "trim_start_matches"
                        | "trim_end_matches"
                ) {
                    return Some(TY_STR_REF);
                }
                let rty = self.quick_infer_expr_ty(receiver)?;
                if method == "into_owned"
                    && args.is_empty()
                    && let Some((gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "Cow"
                    && let Some(&MonoArg::Type(inner_t)) = margs.first()
                {
                    if inner_t == TY_STR {
                        return self.sema.core_string_ty();
                    }
                    if let TypeKind::Slice(elem) = self.sema.types.get(inner_t).clone()
                        && let Some(vgid) = self.sema.core_vec_gid()
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(elem)],
                            expr.span,
                        )
                    {
                        return Some(vt);
                    }
                    return Some(inner_t);
                }
                if matches!(
                    method.as_str(),
                    "replace"
                        | "to_lowercase"
                        | "to_uppercase"
                        | "to_ascii_lowercase"
                        | "to_ascii_uppercase"
                ) && (self.sema.types.is_str_ref(rty) || self.sema.is_string_ty(rty))
                    && let Some(str_ty) = self.sema.core_string_ty()
                {
                    return Some(str_ty);
                }
                if method == "map_err"
                    && args.len() == 1
                    && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                    && let Some(err_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let new_err = match &args[0].kind {
                        ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } if cparams.len() == 1 => {
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&cparams[0].pat, err_v.fields[0].ty, "");
                            let mapped = self.quick_infer_expr_ty(cbody);
                            self.hint_env.truncate(mark);
                            mapped
                        }
                        ExprKind::Path { segs, .. } => self
                            .sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .map(|(ety, _)| ety)
                            .or_else(|| {
                                self.sema
                                    .resolve_type_path(segs, self.mod_id, self.self_ty)
                                    .filter(|&st_ty| {
                                        matches!(self.sema.types.get(st_ty), TypeKind::Struct(st) if st.is_tuple && st.fields.len() == 1)
                                    })
                            })
                            .or_else(|| {
                                self.sema
                                    .resolve_fn_path(segs, self.mod_id, self.self_ty)
                                    .map(|fid| self.sema.fn_sigs[fid.0 as usize].ret)
                            }),
                        _ => None,
                    };
                    if let Some(new_et) = new_err
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_v.fields[0].ty), MonoArg::Type(new_et)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                }
                if matches!(method.as_str(), "first" | "last" | "first_mut" | "last_mut")
                    && args.is_empty()
                {
                    let is_mut = matches!(method.as_str(), "first_mut" | "last_mut");
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let elem = match self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => self.sema.vec_elem_ty(inner),
                    };
                    if let Some(e) = elem
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        let eref = self.sema.types.intern_ref(is_mut, e);
                        if let Ok(opt) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(eref)],
                            expr.span,
                        ) {
                            return Some(opt);
                        }
                    }
                }
                if matches!(
                    method.as_str(),
                    "split_first" | "split_first_mut" | "split_last" | "split_last_mut"
                ) && args.is_empty()
                {
                    let is_mut = matches!(method.as_str(), "split_first_mut" | "split_last_mut");
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let elem = match self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => self.sema.vec_elem_ty(inner),
                    };
                    if let Some(e) = elem
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        let eref = self.sema.types.intern_ref(is_mut, e);
                        let sl = self.sema.types.intern_slice(e);
                        let sref = self.sema.types.intern_ref(is_mut, sl);
                        let pair = self.sema.types.intern_tuple(vec![eref, sref]);
                        if let Ok(opt) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(pair)],
                            expr.span,
                        ) {
                            return Some(opt);
                        }
                    }
                }
                if matches!(
                    method.as_str(),
                    "split_at"
                        | "split_at_mut"
                        | "split_at_checked"
                        | "split_at_unchecked"
                        | "split_at_mut_checked"
                        | "split_at_mut_unchecked"
                ) && args.len() == 1
                {
                    let is_mut = matches!(
                        method.as_str(),
                        "split_at_mut" | "split_at_mut_checked" | "split_at_mut_unchecked"
                    );
                    let is_checked =
                        matches!(method.as_str(), "split_at_checked" | "split_at_mut_checked");
                    let pair_ty = if self.sema.types.is_str_ref(rty) {
                        let sref = self.sema.types.intern_ref(is_mut, TY_STR);
                        Some(self.sema.types.intern_tuple(vec![sref, sref]))
                    } else {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        let elem = match self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => self.sema.vec_elem_ty(inner),
                        };
                        elem.map(|e| {
                            let sl = self.sema.types.intern_slice(e);
                            let sref = self.sema.types.intern_ref(is_mut, sl);
                            self.sema.types.intern_tuple(vec![sref, sref])
                        })
                    };
                    if let Some(pair) = pair_ty {
                        if is_checked {
                            if let Some(ogid) = self.sema.core_option_gid()
                                && let Ok(opt) = self.sema.instantiate_generic_type_mono(
                                    ogid,
                                    vec![MonoArg::Type(pair)],
                                    expr.span,
                                )
                            {
                                return Some(opt);
                            }
                        } else {
                            return Some(pair);
                        }
                    }
                }
                let is_opt_or_bound =
                    self.sema
                        .mono_type_origin
                        .get(&rty)
                        .is_some_and(|(gid, _)| {
                            matches!(
                                self.sema.generic_types[gid.0 as usize].name.as_str(),
                                "Option" | "Bound"
                            )
                        });
                if matches!(
                    method.as_str(),
                    "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
                ) && args.len() == 1
                    && matches!(args[0].kind, ExprKind::Range { .. })
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let elem = self.sema.vec_elem_ty(inner_r).or_else(|| {
                        match self.sema.types.get(inner_r) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            TypeKind::Str => Some(TY_U8),
                            _ => None,
                        }
                    });
                    if let Some(e) = elem {
                        let is_mut = matches!(method.as_str(), "get_mut" | "get_unchecked_mut");
                        let sl = if matches!(self.sema.types.get(inner_r), TypeKind::Str) {
                            TY_STR
                        } else {
                            self.sema.types.intern_slice(e)
                        };
                        let sl_ref = self.sema.types.intern_ref(is_mut, sl);
                        if matches!(method.as_str(), "get_unchecked" | "get_unchecked_mut") {
                            return Some(sl_ref);
                        }
                        if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(sl_ref)],
                            expr.span,
                        ) {
                            return Some(ot);
                        }
                    }
                }
                if method == "position"
                    && args.len() == 1
                    && let Some(ogid) = self.sema.core_option_gid()
                    && let Ok(opt) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(TY_USIZE)],
                        expr.span,
                    )
                {
                    return Some(opt);
                }
                if matches!(
                    method.as_str(),
                    "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
                ) && args.len() == 1
                    && !matches!(args[0].kind, ExprKind::Range { .. })
                    && let Some(opt_gid) = self.sema.core_option_gid()
                {
                    let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let is_mut = matches!(method.as_str(), "get_mut" | "get_unchecked_mut");
                    let val_ty = self
                        .sema
                        .vec_elem_ty(inner_r)
                        .or_else(|| match self.sema.types.get(inner_r) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => None,
                        })
                        .or_else(|| {
                            self.sema
                                .mono_type_origin
                                .get(&inner_r)
                                .and_then(|(gid, ma)| {
                                    let gname =
                                        self.sema.generic_types[gid.0 as usize].name.as_str();
                                    if matches!(gname, "BTreeMap" | "HashMap" | "IndexMap")
                                        && let Some(&MonoArg::Type(v)) = ma.get(1)
                                    {
                                        Some(v)
                                    } else {
                                        None
                                    }
                                })
                        });
                    if let Some(vt) = val_ty {
                        let vref = self.sema.types.intern_ref(is_mut, vt);
                        if matches!(method.as_str(), "get_unchecked" | "get_unchecked_mut") {
                            return Some(vref);
                        }
                        if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(vref)],
                            expr.span,
                        ) {
                            return Some(ot);
                        }
                    }
                }
                if method == "parse"
                    && args.is_empty()
                    && ty_args.len() == 1
                    && let GenericArg::Type(te) = &ty_args[0]
                    && !type_expr_has_infer(te)
                    && let Ok(target_ty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let err_ty = self
                        .sema
                        .core_trait_id("str", "FromStr")
                        .and_then(|tid| self.sema.resolve_assoc_type(target_ty, Some(tid), "Err"))
                        .unwrap_or(TY_UNIT);
                    if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(target_ty), MonoArg::Type(err_ty)],
                        expr.span,
                    ) {
                        return Some(rt);
                    }
                }
                if method == "filter"
                    && args.len() == 1
                    && self
                        .sema
                        .mono_type_origin
                        .get(&rty)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                {
                    return Some(rty);
                }
                if is_opt_or_bound
                    && matches!(method.as_str(), "cloned" | "copied")
                    && args.is_empty()
                    && let Some((gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                    && let Some(&MonoArg::Type(inner_t)) = margs.first()
                    && let Some(deref_t) = self.sema.types.deref_inner(inner_t)
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(deref_t)],
                        expr.span,
                    )
                {
                    return Some(ot);
                }
                if !is_opt_or_bound
                    && matches!(method.as_str(), "cloned" | "copied")
                    && args.is_empty()
                    && let Some(cgid) = self.sema.resolve_generic_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("iter"),
                            String::from(if method == "cloned" {
                                "Cloned"
                            } else {
                                "Copied"
                            }),
                        ],
                        self.mod_id,
                    )
                    && let Ok(ct) = self.sema.instantiate_generic_type_mono(
                        cgid,
                        vec![MonoArg::Type(rty)],
                        expr.span,
                    )
                {
                    return Some(ct);
                }
                if method == "find"
                    && args.len() == 1
                    && let Some(item_ty) = self.infer_for_iter_elem_ty(receiver, false)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(item_ty)],
                        expr.span,
                    )
                {
                    return Some(ot);
                }
                if method == "then"
                    && args.len() == 1
                    && rty == TY_BOOL
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.is_empty()
                    && let Some(bt) = self.quick_infer_expr_ty(cbody)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(bt)],
                        expr.span,
                    )
                {
                    return Some(ot);
                }
                if method == "flatten"
                    && args.is_empty()
                    && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
                    && let Some(some_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                    && self
                        .sema
                        .mono_type_origin
                        .get(&some_v.fields[0].ty)
                        .is_some_and(|(gid, _)| Some(*gid) == self.sema.core_option_gid())
                {
                    return Some(some_v.fields[0].ty);
                }
                if method == "map"
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.len() == 1
                {
                    let inner_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    if let TypeKind::Enum(et) = self.sema.types.get(inner_rty).clone() {
                        if let Some(some_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Some" && v.fields.len() == 1)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                        {
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&cparams[0].pat, some_v.fields[0].ty, "");
                            let mapped = self.quick_infer_expr_ty(cbody);
                            self.hint_env.truncate(mark);
                            if let Some(mt) = mapped
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(mt)],
                                    expr.span,
                                )
                            {
                                return Some(ot);
                            }
                        } else if let Some(ready_v) = et
                            .variants
                            .iter()
                            .find(|v| v.name == "Ready" && v.fields.len() == 1)
                            && let Some(poll_gid) = self.sema.core_poll_gid()
                        {
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&cparams[0].pat, ready_v.fields[0].ty, "");
                            let mapped = self.quick_infer_expr_ty(cbody);
                            self.hint_env.truncate(mark);
                            if let Some(mt) = mapped
                                && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                                    poll_gid,
                                    vec![MonoArg::Type(mt)],
                                    expr.span,
                                )
                            {
                                return Some(pt);
                            }
                        }
                    }
                }
                if method == "try_with"
                    && args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &args[0].kind
                    && cparams.len() == 1
                    && let Some((gid, margs)) = self.sema.mono_type_origin.get(&rty).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "LocalKey"
                    && let Some(&MonoArg::Type(lk_inner)) = margs.first()
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let ref_inner = self.sema.types.intern_ref(false, lk_inner);
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&cparams[0].pat, ref_inner, "");
                    let res_ok = self.quick_infer_expr_ty(cbody);
                    self.hint_env.truncate(mark);
                    if let Some(ok_t) = res_ok
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_t), MonoArg::Type(TY_UNIT)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                }
                if method == "call"
                    && args.len() == 1
                    && let ExprKind::Path { segs, .. } = &args[0].kind
                {
                    if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
                        if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                            self.sema.errors.push(e);
                        }
                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                    }
                    if let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id) {
                        return Some(self.sema.extern_fns[eid.0 as usize].ret);
                    }
                    if segs.len() >= 2
                        && let Some(owner) = self.sema.resolve_type_path_or_assoc(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(fid) =
                            self.sema.get_inherent_method(owner, segs.last().unwrap())
                    {
                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                    }
                }
                if method == "call"
                    && args.len() == 2
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args: vta,
                    } = &args[0].kind
                    && parent_ty_args.is_empty()
                    && vta.is_empty()
                    && let Some((enum_ty, v_idx)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
                    && et.variants[v_idx].fields.len() == 1
                    && let Some((rpc_gid, rpc_margs)) = self
                        .sema
                        .mono_type_origin
                        .get(&et.variants[v_idx].fields[0].ty)
                        .cloned()
                    && self.sema.generic_types[rpc_gid.0 as usize].name == "Rpc"
                    && let Some(&MonoArg::Type(rpc_ret_ty)) = rpc_margs.get(1)
                    && let Some((_, _, fdecl, _, fmod, _)) =
                        self.sema.find_trait_impl_method(rty, "call", None)
                    && let Some(TypeExpr {
                        kind: TypeExprKind::Path { segs: rsegs, .. },
                        ..
                    }) = &fdecl.ret
                    && let Some(pr_gid) = self.sema.resolve_generic_type_path(rsegs, fmod)
                    && let Ok(pr_ty) = self.sema.instantiate_generic_type_mono(
                        self.unwrap_generic_type_alias(pr_gid),
                        vec![MonoArg::Type(rpc_ret_ty)],
                        expr.span,
                    )
                {
                    return Some(pr_ty);
                }
                if method == "iter" {
                    let elem = self.sema.vec_elem_ty(rty).or_else(|| {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        match self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => self.sema.vec_elem_ty(inner),
                        }
                    });
                    if let Some(et) = elem
                        && let Some(iter_gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("slice"),
                                String::from("SliceIter"),
                            ],
                            self.mod_id,
                        )
                        && let Ok(it) = self.sema.instantiate_generic_type_mono(
                            iter_gid,
                            vec![MonoArg::Type(et)],
                            expr.span,
                        )
                    {
                        return Some(it);
                    }
                }
                if method == "map"
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                    && let Some(pgid) = self.sema.mono_type_origin.get(&rty).map(|&(g, _)| g)
                    && self.sema.generic_types[pgid.0 as usize].name == "Poll"
                    && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ready" && v.fields.len() == 1)
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, v.fields[0].ty, "");
                    let mapped = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    if let Some(mt) = mapped
                        && let Ok(pt) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(mt)],
                            expr.span,
                        )
                    {
                        return Some(pt);
                    }
                }
                if method == "map"
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                    && let Some((egid, emargs)) = self.sema.mono_type_origin.get(&rty).cloned()
                    && (Some(egid) == self.sema.core_result_gid()
                        || Some(egid) == self.sema.core_option_gid())
                    && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, v.fields[0].ty, "");
                    let mapped = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    if let Some(mt) = mapped {
                        let new_margs = if Some(egid) == self.sema.core_result_gid()
                            && let Some(err_ma) = emargs.get(1)
                        {
                            vec![MonoArg::Type(mt), err_ma.clone()]
                        } else {
                            vec![MonoArg::Type(mt)]
                        };
                        if let Ok(nt) = self
                            .sema
                            .instantiate_generic_type_mono(egid, new_margs, expr.span)
                        {
                            return Some(nt);
                        }
                    }
                }
                if matches!(method.as_str(), "ok_or" | "ok_or_else")
                    && args.len() == 1
                    && self
                        .sema
                        .mono_type_origin
                        .get(&rty)
                        .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
                    && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
                    && let Some(sv) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let err_ty = if method == "ok_or" {
                        self.quick_infer_expr_ty(&args[0])
                    } else if let ExprKind::Closure { body, .. } = &args[0].kind {
                        self.quick_infer_expr_ty(body)
                    } else {
                        None
                    };
                    if let Some(et_ty) = err_ty
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(sv.fields[0].ty), MonoArg::Type(et_ty)],
                            expr.span,
                        )
                    {
                        return Some(res_ty);
                    }
                }
                if method == "and_then"
                    && args.len() == 1
                    && let ExprKind::Closure { params, body, .. } = &args[0].kind
                    && params.len() == 1
                    && let TypeKind::Enum(et) = self.sema.types.get(rty).clone()
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, v.fields[0].ty, "");
                    let res = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                let derefs_to_str = self.sema.types.is_str_ref(rty)
                    || self.sema.core_string_ty()
                        == Some(self.sema.types.deref_inner(rty).unwrap_or(rty))
                    || self.sema.core_trait_id("ops", "Deref").and_then(|dtid| {
                        let base = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        self.sema.resolve_assoc_type(base, Some(dtid), "Target")
                    }) == Some(TY_STR);
                if matches!(
                    method.as_str(),
                    "strip_prefix" | "strip_suffix" | "strip_circumfix"
                ) && derefs_to_str
                    && let Some(ogid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(TY_STR_REF)],
                        expr.span,
                    )
                {
                    return Some(ot);
                }
                if method == "split"
                    && derefs_to_str
                    && let Some(st) = self.sema.resolve_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("str"),
                            String::from("StrSplit"),
                        ],
                        self.mod_id,
                        None,
                    )
                {
                    return Some(st);
                }
                if method == "to_vec"
                    && args.is_empty()
                    && ty_args.is_empty()
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    let elem_opt = match self.sema.types.get(inner) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        _ => None,
                    };
                    if let Some(elem) = elem_opt
                        && !self.sema.types.is_unsized(elem)
                        && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(elem)],
                            expr.span,
                        )
                    {
                        return Some(vt);
                    }
                }
                if self.sema.types.is_int(rty) {
                    match method.as_str() {
                        "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "wrapping_div"
                        | "wrapping_rem" | "wrapping_shl" | "wrapping_shr" | "wrapping_neg"
                        | "wrapping_abs" | "saturating_add" | "saturating_sub"
                        | "saturating_mul" | "saturating_div" | "saturating_pow"
                        | "saturating_neg" | "saturating_abs" | "rotate_left" | "rotate_right"
                        | "swap_bytes" | "reverse_bits" | "to_le" | "to_be" | "from_le"
                        | "from_be" | "abs" | "pow" | "min" | "max" | "clamp" => return Some(rty),
                        "count_ones" | "count_zeros" | "leading_zeros" | "trailing_zeros"
                        | "leading_ones" | "trailing_ones" => return Some(TY_U32),
                        _ => {}
                    }
                }
                if let TypeKind::Ptr { inner, .. } = self.sema.types.get(rty).clone() {
                    match method.as_str() {
                        "add"
                        | "sub"
                        | "offset"
                        | "wrapping_add"
                        | "wrapping_sub"
                        | "wrapping_offset"
                        | "byte_add"
                        | "byte_sub"
                        | "byte_offset"
                        | "wrapping_byte_add"
                        | "wrapping_byte_sub"
                        | "wrapping_byte_offset" => return Some(rty),
                        "cast_const" => return Some(self.sema.types.intern_ptr(false, inner)),
                        "cast_mut" => return Some(self.sema.types.intern_ptr(true, inner)),
                        "is_null" => return Some(TY_BOOL),
                        _ => {}
                    }
                }
                let is_method_fn = |fdecl: &FnDecl| {
                    matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        || matches!(
                            fdecl.params.first(),
                            Some(FnParam::Typed { pat, .. })
                                if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                        )
                };
                // Pass 1: inherent & generic-impl methods along the deref chain take
                // precedence over trait methods (e.g. `StateSet::min` over `Ord::min`,
                // `LitStr::parse<T>(&self)` over `<LitStr as Parse>::parse`).
                let mut cur = rty;
                loop {
                    if let TypeKind::DynTrait(dt) = self.sema.types.get(cur).clone() {
                        let dsubst = self.sema.dyn_trait_subst(&dt);
                        let mut tids = vec![TraitId(dt.trait_id as u32)];
                        tids.extend(self.sema.collect_supertraits(TraitId(dt.trait_id as u32)));
                        for tid in tids {
                            let tr = self.sema.traits[tid.0 as usize].clone();
                            if let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(f) if f.name == *method && is_method_fn(f) => {
                                    Some(f.clone())
                                }
                                _ => None,
                            }) {
                                if let Some(ref ret_te) = fdecl.ret {
                                    if let Some(rt) = self.try_resolve_under(
                                        ret_te,
                                        tr.mod_id,
                                        Some(cur),
                                        Some(&dsubst),
                                        &BTreeMap::new(),
                                        &BTreeMap::new(),
                                    ) {
                                        return Some(rt);
                                    }
                                } else {
                                    return Some(TY_UNIT);
                                }
                            }
                        }
                    }
                    let skip_inherent_tp =
                        {
                            let base_cur = self.sema.types.deref_inner(cur).unwrap_or(cur);
                            let is_tp_recv = matches!(&receiver.kind, ExprKind::Field { .. })
                                || matches!(
                                    &receiver.kind,
                                    ExprKind::Path { segs, parent_ty_args, ty_args }
                                        if segs.len() == 1
                                            && parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && self.type_param_vars.contains(&segs[0])
                                );
                            is_tp_recv
                                && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                                    self.sema.subst_stack.last().is_some_and(|s| {
                                        s.types.get(gname) == Some(&cur)
                                            || s.types.get(gname) == Some(&base_cur)
                                    }) && btids.iter().any(|btid| {
                                        self.sema.traits[btid.0 as usize].decl.items.iter().any(
                                            |it| {
                                                matches!(
                                                    it,
                                                    TraitItem::Fn(f)
                                                        if f.name == *method
                                                            && matches!(
                                                                f.params.first(),
                                                                Some(FnParam::SelfParam { .. })
                                                            )
                                                )
                                            },
                                        ) && (self.sema.type_implements_trait(cur, *btid)
                                            || self.sema.type_implements_trait(base_cur, *btid))
                                    })
                                })
                        };
                    if !skip_inherent_tp
                        && let Some(fid) = self.sema.get_inherent_method(cur, method)
                        && {
                            let sig = &self.sema.fn_sigs[fid.0 as usize];
                            sig.self_param.is_some()
                                || (sig.self_param.is_none()
                                    && sig.params.len() == args.len() + 1
                                    && (sig.params[0] == rty
                                        || self.sema.types.deref_inner(sig.params[0]) == Some(rty)
                                        || self.sema.types.deref_inner(rty) == Some(sig.params[0])))
                        }
                    {
                        if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                            self.sema.errors.push(e);
                        }
                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                    }
                    if !skip_inherent_tp
                        && let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.sema.find_generic_impl_method(cur, method)
                        && is_method_fn(&fdecl)
                    {
                        if !fdecl.generics.is_empty() && ty_args.is_empty() {
                            if let Some(TypeExpr {
                                kind:
                                    TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                        ..
                                    },
                                ..
                            }) = &fdecl.ret
                                && rsegs.len() == 1
                                && rargs.is_empty()
                            {
                                let ret_param = rsegs[0].as_str();
                                let mut non_self_idx = 0usize;
                                for p in &fdecl.params {
                                    let FnParam::Typed { pat, ty: pte, .. } = p else {
                                        continue;
                                    };
                                    if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                                    {
                                        continue;
                                    }
                                    let ret_closure_fb: Option<&FnBound> = match &pte.kind {
                                        TypeExprKind::ImplFn(fb)
                                            if fb.ret.as_deref().is_some_and(|r| {
                                                matches!(
                                                    &r.kind,
                                                    TypeExprKind::Path { segs, args, .. }
                                                        if segs.len() == 1
                                                            && args.is_empty()
                                                            && segs[0] == ret_param
                                                )
                                            }) =>
                                        {
                                            Some(fb)
                                        }
                                        TypeExprKind::Path {
                                            segs: psegs,
                                            args: pargs,
                                            ..
                                        } if psegs.len() == 1 && pargs.is_empty() => {
                                            let pname = psegs[0].as_str();
                                            fdecl.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type {
                                                    name,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } if name == pname
                                                    && fb.ret.as_deref().is_some_and(|r| {
                                                        matches!(
                                                            &r.kind,
                                                            TypeExprKind::Path { segs, args, .. }
                                                                if segs.len() == 1
                                                                    && args.is_empty()
                                                                    && segs[0] == ret_param
                                                        )
                                                    }) =>
                                                {
                                                    Some(fb)
                                                }
                                                _ => None,
                                            })
                                        }
                                        _ => None,
                                    };
                                    if let Some(fb) = ret_closure_fb
                                        && let Some(arg_e) = args.get(non_self_idx)
                                        && let ExprKind::Closure {
                                            params: cparams,
                                            body,
                                            ..
                                        } = &arg_e.kind
                                    {
                                        let mark = self.hint_env.len();
                                        let saved_subst =
                                            core::mem::take(&mut self.sema.subst_stack);
                                        self.sema.subst_stack.push(imp_subst.clone());
                                        for (cp, fb_pte) in cparams.iter().zip(fb.params.iter()) {
                                            if let Ok(pty) =
                                                self.sema.resolve_type(fb_pte, imp_mod, Some(cur))
                                            {
                                                self.push_pat_hint_bindings(&cp.pat, pty, "");
                                            } else {
                                                let mut pnames =
                                                    alloc::collections::BTreeSet::new();
                                                super::super::closures::collect_pat_bindings(
                                                    &cp.pat,
                                                    &mut pnames,
                                                );
                                                for pn in pnames {
                                                    self.hint_env.push((pn, None));
                                                }
                                            }
                                        }
                                        self.sema.subst_stack = saved_subst;
                                        let rt = self.quick_infer_expr_ty(body);
                                        self.hint_env.truncate(mark);
                                        if let Some(rt) = rt {
                                            return Some(rt);
                                        }
                                    }
                                    non_self_idx += 1;
                                }
                            }
                            let mut fn_inf_t = BTreeMap::new();
                            let mut fn_inf_c = BTreeMap::new();
                            let mut non_self_idx = 0usize;
                            for p in &fdecl.params {
                                let FnParam::Typed { pat, ty: pte, .. } = p else {
                                    continue;
                                };
                                if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                                {
                                    continue;
                                }
                                if let Some(arg_e) = args.get(non_self_idx) {
                                    if let ExprKind::Closure {
                                        params: cparams,
                                        body: cbody,
                                        ..
                                    } = &arg_e.kind
                                    {
                                        let fb_opt: Option<&FnBound> = match &pte.kind {
                                            TypeExprKind::ImplFn(fb) => Some(fb),
                                            TypeExprKind::Path {
                                                segs: psegs,
                                                args: pargs,
                                                ..
                                            } if psegs.len() == 1 && pargs.is_empty() => {
                                                let pname = psegs[0].as_str();
                                                fdecl.generics.iter().find_map(|gp| match gp {
                                                    GenericParam::Type {
                                                        name,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } if name == pname => Some(fb),
                                                    _ => None,
                                                })
                                            }
                                            _ => None,
                                        };
                                        if let Some(fb) = fb_opt
                                            && let Some(fb_ret) = fb.ret.as_deref()
                                        {
                                            let mark = self.hint_env.len();
                                            for (cp, fb_pte) in cparams.iter().zip(fb.params.iter())
                                            {
                                                if let Some(pty) = self.try_resolve_under(
                                                    fb_pte,
                                                    imp_mod,
                                                    Some(cur),
                                                    Some(&imp_subst),
                                                    &fn_inf_t,
                                                    &fn_inf_c,
                                                ) {
                                                    self.push_pat_hint_bindings(&cp.pat, pty, "");
                                                } else {
                                                    self.push_pat_shadow_none(&cp.pat, "");
                                                }
                                            }
                                            let rt = self.quick_infer_expr_ty(cbody);
                                            self.hint_env.truncate(mark);
                                            if let Some(rt) = rt {
                                                self.sema.unify_type_expr(
                                                    fb_ret,
                                                    rt,
                                                    &fdecl.generics,
                                                    &mut fn_inf_t,
                                                    &mut fn_inf_c,
                                                    imp_mod,
                                                    Some(cur),
                                                );
                                            }
                                        }
                                    } else if let Some(at) = self.quick_infer_expr_ty(arg_e) {
                                        self.sema.unify_type_expr(
                                            pte,
                                            at,
                                            &fdecl.generics,
                                            &mut fn_inf_t,
                                            &mut fn_inf_c,
                                            imp_mod,
                                            Some(cur),
                                        );
                                    }
                                }
                                non_self_idx += 1;
                            }
                            if !fn_inf_t.is_empty() || !fn_inf_c.is_empty() {
                                self.propagate_trait_bound_args(
                                    &fdecl.generics,
                                    &mut fn_inf_t,
                                    &mut fn_inf_c,
                                    imp_mod,
                                );
                            }
                            if let Some(ref ret_te) = fdecl.ret
                                && let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    imp_mod,
                                    Some(cur),
                                    Some(&imp_subst),
                                    &fn_inf_t,
                                    &fn_inf_c,
                                )
                            {
                                return Some(rt);
                            }
                            return None;
                        }
                        let mut fn_inf_t = BTreeMap::new();
                        let mut fn_inf_c = BTreeMap::new();
                        let mut ok_args = true;
                        for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                            match (gp, ga) {
                                (GenericParam::Type { name, .. }, GenericArg::Type(te)) => {
                                    if let Ok(t) =
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                    {
                                        fn_inf_t.insert(name.clone(), t);
                                    } else {
                                        ok_args = false;
                                        break;
                                    }
                                }
                                (
                                    GenericParam::Const { name, ty: cte, .. },
                                    GenericArg::Const(ce),
                                ) => {
                                    let cty = self
                                        .sema
                                        .resolve_type(cte, imp_mod, Some(cur))
                                        .unwrap_or(TY_USIZE);
                                    if let Ok((cv, _)) = self.sema.eval_const_expr(
                                        ce,
                                        Some(cty),
                                        self.mod_id,
                                        self.self_ty,
                                    ) && let Some(v) = cv.as_i128()
                                    {
                                        fn_inf_c.insert(name.clone(), (v, cty));
                                    } else {
                                        ok_args = false;
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if ok_args {
                            if let Some(ref ret_te) = fdecl.ret {
                                if let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    imp_mod,
                                    Some(cur),
                                    Some(&imp_subst),
                                    &fn_inf_t,
                                    &fn_inf_c,
                                ) {
                                    return Some(rt);
                                }
                                if fdecl.generics.is_empty()
                                    && ty_args.is_empty()
                                    && crate::rust::sema::type_expr_has_impl_trait(ret_te)
                                {
                                    let impl_gens =
                                        self.sema.generic_impls[impl_idx].block.generics.clone();
                                    let mut mono_args = Vec::with_capacity(impl_gens.len());
                                    for gp in &impl_gens {
                                        match gp {
                                            GenericParam::Type { name, .. } => {
                                                if let Some(&tid) = imp_subst.types.get(name) {
                                                    mono_args.push(MonoArg::Type(tid));
                                                }
                                            }
                                            GenericParam::Const { name, .. } => {
                                                if let Some(&(val, _)) = imp_subst.consts.get(name)
                                                {
                                                    mono_args.push(MonoArg::Const(val));
                                                }
                                            }
                                        }
                                    }
                                    if let Ok(fid) = self.sema.instantiate_mono_fn(
                                        MonoFnKey::ImplMethod {
                                            impl_idx,
                                            method_name: method.clone(),
                                        },
                                        mono_args,
                                        imp_mod,
                                        imp_file,
                                        Some(cur),
                                        &fdecl,
                                        &fattrs,
                                        imp_subst,
                                        expr.span,
                                    ) {
                                        if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                                            self.sema.errors.push(e);
                                        }
                                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                                    }
                                }
                            } else {
                                return Some(TY_UNIT);
                            }
                        }
                    }
                    if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur) {
                        cur = *inner;
                        continue;
                    }
                    if let Some(bin) = self.sema.box_inner_ty(cur) {
                        cur = bin;
                        continue;
                    }
                    if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some(dt) =
                            self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
                        && dt != cur
                    {
                        cur = dt;
                        continue;
                    }
                    break;
                }
                // Pass 2: trait methods along the deref chain.
                let mut cur = rty;
                loop {
                    if method == "into_iter"
                        && let Some(iitid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(iter_ty) =
                            self.sema.resolve_assoc_type(cur, Some(iitid), "IntoIter")
                    {
                        return Some(iter_ty);
                    }
                    // Respect explicit `Borrow<Q>` / `BorrowMut<Q>` / `AsRef<Q>` / `AsMut<Q>`
                    // parameter/type bounds (e.g. `impl<Q, K> Equivalent<K> for Q where K: Borrow<Q>`)
                    // instead of blindly guessing `impl<T> Borrow<T> for &T`.
                    if matches!(
                        method.as_str(),
                        "borrow" | "borrow_mut" | "as_ref" | "as_mut"
                    ) && args.is_empty()
                    {
                        let is_mut = matches!(method.as_str(), "borrow_mut" | "as_mut");
                        let want_tid = match method.as_str() {
                            "borrow" => self.sema.core_trait_id("borrow", "Borrow"),
                            "borrow_mut" => self.sema.core_trait_id("borrow", "BorrowMut"),
                            "as_ref" => self.sema.core_trait_id("convert", "AsRef"),
                            _ => self.sema.core_trait_id("convert", "AsMut"),
                        };
                        if let Some(wtid) = want_tid {
                            let recv_name = match &receiver.kind {
                                ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } if segs.len() == 1
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty() =>
                                {
                                    Some(segs[0].as_str())
                                }
                                _ => None,
                            };
                            let bound_target = recv_name
                                .and_then(|vn| self.param_trait_bound_hints.get(vn))
                                .and_then(|hs| {
                                    hs.iter()
                                        .find(|(t, a)| *t == wtid && a.len() == 1)
                                        .map(|(_, a)| a[0])
                                })
                                .or_else(|| {
                                    let base = self.sema.types.deref_inner(cur).unwrap_or(cur);
                                    self.ty_trait_bound_hints
                                        .get(&cur)
                                        .or_else(|| self.ty_trait_bound_hints.get(&base))
                                        .and_then(|hs| {
                                            hs.iter()
                                                .find(|(t, a)| *t == wtid && a.len() == 1)
                                                .map(|(_, a)| a[0])
                                        })
                                });
                            if let Some(bt) = bound_target {
                                return Some(self.sema.types.intern_ref(is_mut, bt));
                            }
                            if matches!(method.as_str(), "borrow" | "borrow_mut")
                                && self.sema.types.deref_inner(cur).is_some()
                            {
                                return None;
                            }
                        }
                    }
                    let skip_blanket_borrow = matches!(method.as_str(), "borrow" | "borrow_mut")
                        && self.sema.core_trait_id("ops", "Deref").is_some_and(|dtid| {
                            self.sema
                                .resolve_assoc_type(cur, Some(dtid), "Target")
                                .is_some_and(|dt| {
                                    self.sema.get_inherent_method(dt, method).is_some()
                                        || self.sema.find_generic_impl_method(dt, method).is_some()
                                })
                        });
                    if !skip_blanket_borrow {
                        let mut found_tr = None;
                        let scope_tids: Vec<TraitId> = self.sema.modules[self.mod_id]
                            .traits
                            .values()
                            .copied()
                            .collect();
                        for tid in scope_tids {
                            let tr = &self.sema.traits[tid.0 as usize];
                            if tr.decl.generics.is_empty()
                                && tr.decl.items.iter().any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == *method
                                                && is_method_fn(f)
                                                && f.params.len() == args.len() + 1
                                    )
                                })
                                && let Some(m) =
                                    self.sema.find_trait_impl_method(cur, method, Some(tid))
                            {
                                found_tr = Some(m);
                                break;
                            }
                        }
                        if found_tr.is_none() {
                            found_tr = self.sema.find_trait_impl_method(cur, method, None);
                        }
                        if let Some((impl_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            found_tr
                            && is_method_fn(&fdecl)
                            && fdecl.params.len() == args.len() + 1
                        {
                            let Some(ref ret_te) = fdecl.ret else {
                                return Some(TY_UNIT);
                            };
                            let mut fn_inf_t = BTreeMap::new();
                            let mut fn_inf_c = BTreeMap::new();
                            let mut ok_args = true;
                            for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                                match (gp, ga) {
                                    (GenericParam::Type { name, .. }, GenericArg::Type(te)) => {
                                        if let Ok(t) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                        {
                                            fn_inf_t.insert(name.clone(), t);
                                        } else {
                                            ok_args = false;
                                            break;
                                        }
                                    }
                                    (
                                        GenericParam::Const { name, ty: cte, .. },
                                        GenericArg::Const(ce),
                                    ) => {
                                        let cty = self
                                            .sema
                                            .resolve_type(cte, fn_mod, Some(cur))
                                            .unwrap_or(TY_USIZE);
                                        if let Ok((cv, _)) = self.sema.eval_const_expr(
                                            ce,
                                            Some(cty),
                                            self.mod_id,
                                            self.self_ty,
                                        ) && let Some(v) = cv.as_i128()
                                        {
                                            fn_inf_c.insert(name.clone(), (v, cty));
                                        } else {
                                            ok_args = false;
                                            break;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            fn mentions_any(te: &TypeExpr, names: &[&str]) -> bool {
                                match &te.kind {
                                    TypeExprKind::Path { segs, args } => {
                                        (segs.len() == 1
                                            && args.is_empty()
                                            && names.contains(&segs[0].as_str()))
                                            || args.iter().any(|a| match a {
                                                GenericArg::Type(t) => mentions_any(t, names),
                                                GenericArg::Const(ce) => matches!(
                                                    &ce.kind,
                                                    ExprKind::Path { segs: cs, .. }
                                                        if cs.len() == 1
                                                            && names.contains(&cs[0].as_str())
                                                ),
                                            })
                                    }
                                    TypeExprKind::Ref { inner, .. }
                                    | TypeExprKind::Ptr { inner, .. }
                                    | TypeExprKind::Slice(inner)
                                    | TypeExprKind::Array(inner, _) => mentions_any(inner, names),
                                    TypeExprKind::Tuple(es) => {
                                        es.iter().any(|e| mentions_any(e, names))
                                    }
                                    _ => false,
                                }
                            }
                            let unbound_gnames: Vec<&str> = fdecl
                                .generics
                                .iter()
                                .filter_map(|gp| match gp {
                                    GenericParam::Type { name, .. }
                                        if !fn_inf_t.contains_key(name) =>
                                    {
                                        Some(name.as_str())
                                    }
                                    GenericParam::Const { name, .. }
                                        if !fn_inf_c.contains_key(name) =>
                                    {
                                        Some(name.as_str())
                                    }
                                    _ => None,
                                })
                                .collect();
                            if ok_args
                                && (unbound_gnames.is_empty()
                                    || !mentions_any(ret_te, &unbound_gnames))
                                && let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    fn_mod,
                                    Some(cur),
                                    Some(&imp_subst),
                                    &fn_inf_t,
                                    &fn_inf_c,
                                )
                            {
                                return Some(rt);
                            }
                            if fdecl.generics.is_empty()
                                && ty_args.is_empty()
                                && crate::rust::sema::type_expr_has_impl_trait(ret_te)
                            {
                                let impl_gens =
                                    self.sema.trait_impls[impl_idx].block.generics.clone();
                                let mut mono_args = Vec::with_capacity(impl_gens.len());
                                for gp in &impl_gens {
                                    match gp {
                                        GenericParam::Type { name, .. } => {
                                            if let Some(&tid) = imp_subst.types.get(name) {
                                                mono_args.push(MonoArg::Type(tid));
                                            }
                                        }
                                        GenericParam::Const { name, .. } => {
                                            if let Some(&(val, _)) = imp_subst.consts.get(name) {
                                                mono_args.push(MonoArg::Const(val));
                                            }
                                        }
                                    }
                                }
                                if let Ok(fid) = self.sema.instantiate_mono_fn(
                                    MonoFnKey::TraitMethod {
                                        impl_idx,
                                        method_name: method.clone(),
                                    },
                                    mono_args,
                                    fn_mod,
                                    fn_file,
                                    Some(cur),
                                    &fdecl,
                                    &fattrs,
                                    imp_subst,
                                    expr.span,
                                ) {
                                    if let Err(e) = self.sema.ensure_rpit_fn_checked(fid) {
                                        self.sema.errors.push(e);
                                    }
                                    return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                                }
                            }
                        }
                    }
                    if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur) {
                        cur = *inner;
                        continue;
                    }
                    if let Some(bin) = self.sema.box_inner_ty(cur) {
                        cur = bin;
                        continue;
                    }
                    if let Some(deref_tid) = self.sema.core_trait_id("ops", "Deref")
                        && let Some(dt) =
                            self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
                        && dt != cur
                    {
                        cur = dt;
                        continue;
                    }
                    break;
                }
                None
            }
            ExprKind::Field { base, field } => {
                if let FieldName::Named(fname) = field
                    && fname != "await"
                    && let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &base.kind
                    && segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && self.lookup_local(&segs[0]).is_none()
                    && let Some(fty) = self.capturable_field_ty(&segs[0], fname)
                {
                    return Some(fty);
                }
                if matches!(field, FieldName::Named(n) if n == "await")
                    && let ExprKind::Call { callee, args } = &base.kind
                    && let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    if let Some(TypeExpr {
                        kind: TypeExprKind::ImplTrait { assoc_bounds, .. },
                        ..
                    }) = &tpl.decl.ret
                        && let Some((_, _, out_te)) =
                            assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
                    {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        for (gp, ga) in tpl.decl.generics.iter().zip(ty_args.iter()) {
                            if let (GenericParam::Type { name, .. }, GenericArg::Type(te)) =
                                (gp, ga)
                                && !type_expr_has_infer(te)
                                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                inf_types.insert(name.clone(), t);
                            }
                        }
                        let typed_params: Vec<&TypeExpr> = tpl
                            .decl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if let Some(at) = self.quick_infer_expr_ty(a) {
                                self.sema.unify_type_expr(
                                    pte,
                                    at,
                                    &tpl.decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Some(out_ty) = self.try_resolve_under(
                            out_te,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        ) {
                            return Some(out_ty);
                        }
                    }
                }
                if matches!(field, FieldName::Named(n) if n == "await")
                    && let ExprKind::MethodCall {
                        receiver: mrecv,
                        method: mm,
                        ty_args: mta,
                        args: margs,
                    } = &base.kind
                    && let Some(rty_raw) = self.quick_infer_expr_ty(mrecv)
                {
                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                    let method_tpl = self
                        .sema
                        .find_generic_impl_method(rty, mm)
                        .or_else(|| self.sema.find_trait_impl_method(rty, mm, None))
                        .map(|(_, sub, fdecl, _, fmod, _)| (sub, fdecl, fmod));
                    if let Some((imp_subst, fdecl, fmod)) = method_tpl
                        && let Some(TypeExpr {
                            kind: TypeExprKind::ImplTrait { assoc_bounds, .. },
                            ..
                        }) = &fdecl.ret
                        && let Some((_, _, out_te)) =
                            assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
                    {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        for (gp, ga) in fdecl.generics.iter().zip(mta.iter()) {
                            if let (GenericParam::Type { name, .. }, GenericArg::Type(te)) =
                                (gp, ga)
                                && !type_expr_has_infer(te)
                                && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                inf_types.insert(name.clone(), t);
                            }
                        }
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { pat, ty, .. }
                                    if !matches!(
                                        &pat.kind,
                                        PatKind::Ident { name: pn, .. } if pn == "self"
                                    ) =>
                                {
                                    Some(ty)
                                }
                                _ => None,
                            })
                            .collect();
                        for (a, pte) in margs.iter().zip(typed_params.iter()) {
                            if let Some(at) = self.quick_infer_expr_ty(a) {
                                self.sema.unify_type_expr(
                                    pte,
                                    at,
                                    &fdecl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    fmod,
                                    Some(rty),
                                );
                            }
                        }
                        let mut bound_sub = imp_subst.clone();
                        for (k, &v) in &inf_types {
                            bound_sub.types.insert(k.clone(), v);
                        }
                        for (k, &v) in &inf_consts {
                            bound_sub.consts.insert(k.clone(), v);
                        }
                        self.sema.bind_generic_trait_bound_args(
                            &fdecl.generics,
                            fmod,
                            Some(rty),
                            &mut bound_sub,
                        );
                        for (k, v) in bound_sub.types {
                            inf_types.entry(k).or_insert(v);
                        }
                        let unbound_names: Vec<&str> = fdecl
                            .generics
                            .iter()
                            .filter_map(|gp| match gp {
                                GenericParam::Type { name, .. }
                                    if !inf_types.contains_key(name) =>
                                {
                                    Some(name.as_str())
                                }
                                _ => None,
                            })
                            .collect();
                        if !unbound_names.is_empty() {
                            self.sema.sync_trait_impl_index();
                            for gp in &fdecl.generics {
                                if let GenericParam::Type {
                                    name,
                                    trait_bound_args,
                                    ..
                                } = gp
                                    && let Some(&bound_ty) = inf_types.get(name)
                                {
                                    for (bpath, bargs) in trait_bound_args {
                                        let mentions_unbound = bargs.iter().any(|ga| {
                                            matches!(
                                                ga,
                                                GenericArg::Type(te)
                                                    if unbound_names
                                                        .iter()
                                                        .any(|u| type_expr_mentions_ident(te, u))
                                            )
                                        });
                                        if !mentions_unbound {
                                            continue;
                                        }
                                        if let Some(btid) =
                                            self.sema.resolve_trait_path(bpath, fmod)
                                            && let Some(idxs) =
                                                self.sema.trait_impls_by_trait.get(&btid).cloned()
                                        {
                                            for idx in idxs {
                                                let (imp_mod, imp_gens, imp_target, imp_targs) = {
                                                    let imp = &self.sema.trait_impls[idx];
                                                    let Some((_, ref targs)) = imp.block.trait_path
                                                    else {
                                                        continue;
                                                    };
                                                    (
                                                        imp.mod_id,
                                                        imp.block.generics.clone(),
                                                        imp.block.target.clone(),
                                                        targs.clone(),
                                                    )
                                                };
                                                if let Some(isub) = self.sema.match_impl_target(
                                                    &imp_gens,
                                                    &imp_target,
                                                    bound_ty,
                                                    imp_mod,
                                                ) {
                                                    self.sema.push_subst(isub);
                                                    let mut resolved_imp_args = Vec::new();
                                                    for ga in &imp_targs {
                                                        if let GenericArg::Type(ite) = ga {
                                                            resolved_imp_args.push(
                                                                self.sema
                                                                    .resolve_type(
                                                                        ite,
                                                                        imp_mod,
                                                                        Some(bound_ty),
                                                                    )
                                                                    .ok(),
                                                            );
                                                        }
                                                    }
                                                    self.sema.pop_subst();
                                                    for (bga, r_opt) in
                                                        bargs.iter().zip(resolved_imp_args.iter())
                                                    {
                                                        if let (GenericArg::Type(bte), Some(r_ty)) =
                                                            (bga, r_opt)
                                                        {
                                                            self.sema.unify_type_expr(
                                                                bte,
                                                                *r_ty,
                                                                &fdecl.generics,
                                                                &mut inf_types,
                                                                &mut inf_consts,
                                                                fmod,
                                                                Some(rty),
                                                            );
                                                        }
                                                    }
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(out_ty) = self.try_resolve_under(
                            out_te,
                            fmod,
                            Some(rty),
                            Some(&imp_subst),
                            &inf_types,
                            &inf_consts,
                        ) {
                            return Some(out_ty);
                        }
                    }
                }
                let mut bty = self.quick_infer_expr_ty(base)?;
                if matches!(field, FieldName::Named(n) if n == "await") {
                    if let Some(af) = self.sema.async_futures.get(&bty) {
                        return Some(af.output_ty);
                    }
                    if let Some(fut_tid) = self.sema.core_future_trait_id() {
                        if let Some(out) =
                            self.sema.resolve_assoc_type(bty, Some(fut_tid), "Output")
                        {
                            return Some(out);
                        }
                        if let Some(inner) = self.sema.types.deref_inner(bty)
                            && let Some(out) =
                                self.sema.resolve_assoc_type(inner, Some(fut_tid), "Output")
                        {
                            return Some(out);
                        }
                    }
                    if let Some(ifut_tid) = self.sema.core_trait_id("future", "IntoFuture")
                        && let Some(out) =
                            self.sema.resolve_assoc_type(bty, Some(ifut_tid), "Output")
                    {
                        return Some(out);
                    }
                    return None;
                }
                let deref_tid = self.sema.core_trait_id("ops", "Deref");
                for _ in 0..4 {
                    if let TypeKind::Ref { inner, .. } = self.sema.types.get(bty)
                        && (!self.sema.types.is_unsized(*inner)
                            || matches!(self.sema.types.get(*inner), TypeKind::Struct(_)))
                    {
                        bty = *inner;
                        continue;
                    }
                    if let Some(bin) = self.sema.box_inner_ty(bty)
                        && (!self.sema.types.is_unsized(bin)
                            || matches!(self.sema.types.get(bin), TypeKind::Struct(_)))
                    {
                        bty = bin;
                        continue;
                    }
                    let fields_opt = match self.sema.types.get(bty) {
                        TypeKind::Struct(st) => Some(st.fields.as_slice()),
                        TypeKind::Union(ut) => Some(ut.fields.as_slice()),
                        _ => None,
                    };
                    if let Some(fields) = fields_opt {
                        let target = match field {
                            FieldName::Named(n) => n.clone(),
                            FieldName::Index(i) => format!("{i}"),
                        };
                        if let Some(ft) = fields.iter().find(|f| f.name == target).map(|f| f.ty) {
                            return Some(ft);
                        }
                    } else if let TypeKind::Tuple(tt) = self.sema.types.get(bty)
                        && let FieldName::Index(i) = field
                    {
                        return tt.elems.get(*i as usize).copied();
                    }
                    if let Some(dtid) = deref_tid
                        && let Some(dt) = self.sema.resolve_assoc_type(bty, Some(dtid), "Target")
                        && dt != bty
                        && !self.sema.types.is_unsized(dt)
                    {
                        bty = dt;
                        continue;
                    }
                    break;
                }
                match self.sema.types.get(bty) {
                    TypeKind::Struct(st) => {
                        let target = match field {
                            FieldName::Named(n) => n.clone(),
                            FieldName::Index(i) => format!("{i}"),
                        };
                        st.fields.iter().find(|f| f.name == target).map(|f| f.ty)
                    }
                    TypeKind::Union(ut) => {
                        let target = match field {
                            FieldName::Named(n) => n.clone(),
                            FieldName::Index(i) => format!("{i}"),
                        };
                        ut.fields.iter().find(|f| f.name == target).map(|f| f.ty)
                    }
                    TypeKind::Tuple(tt) => {
                        if let FieldName::Index(i) = field {
                            tt.elems.get(*i as usize).copied()
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
                // Detect `pin!(x)` macro expansion: `unsafe { Pin::new_unchecked(&mut { x }) }`.
                if block.stmts.is_empty()
                    && let Some(tail) = block.tail.as_deref()
                    && let ExprKind::Call { callee, args } = &tail.kind
                    && args.len() == 1
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. }
                            if segs.len() >= 2
                                && segs[segs.len() - 2] == "Pin"
                                && matches!(segs.last().map(String::as_str), Some("new" | "new_unchecked"))
                    )
                    && let Some(inner_ref_ty) = self.quick_infer_expr_ty(&args[0])
                    && let Some(pin_gid) = self.sema.core_pin_gid()
                    && let Ok(pty) = self.sema.instantiate_generic_type_mono(
                        pin_gid,
                        vec![MonoArg::Type(inner_ref_ty)],
                        expr.span,
                    )
                {
                    return Some(pty);
                }
                // Detect `futures::select!` / `futures::select_biased!` macro expansion:
                // `{ enum __PrivResult<..> {..} let __select_result = { let mut _0 = fut0; .. }; match __select_result { __PrivResult::_0(pat) => body, .. } }`
                if let Some(tail) = block.tail.as_deref()
                    && let ExprKind::Match { scrutinee, arms } = &tail.kind
                    && is_var_path(scrutinee, "__select_result")
                    && let Some(sel_blk) = block.stmts.iter().find_map(|st| match &st.kind {
                        StmtKind::Let {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name, .. },
                                    ..
                                },
                            init:
                                Some(Expr {
                                    kind: ExprKind::Block { block: sb, .. },
                                    ..
                                }),
                            ..
                        } if name == "__select_result" => Some(sb),
                        _ => None,
                    })
                    && let Some(fut_tid) = self.sema.core_future_trait_id()
                {
                    let mut fut_outs: BTreeMap<String, TypeId> = BTreeMap::new();
                    for sst in &sel_blk.stmts {
                        if let StmtKind::Let {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name, .. },
                                    ..
                                },
                            init: Some(fie),
                            ..
                        } = &sst.kind
                            && name.starts_with('_')
                            && !name.starts_with("__")
                            && let Some(fty_raw) = self.quick_infer_expr_ty(fie)
                        {
                            let fty = self.sema.types.deref_inner(fty_raw).unwrap_or(fty_raw);
                            let inner_f = self
                                .sema
                                .mono_type_origin
                                .get(&fty)
                                .and_then(|(g, ma)| {
                                    (Some(*g) == self.sema.core_pin_gid())
                                        .then(|| {
                                            ma.first().and_then(|a| match a {
                                                MonoArg::Type(t) => Some(
                                                    self.sema.types.deref_inner(*t).unwrap_or(*t),
                                                ),
                                                _ => None,
                                            })
                                        })
                                        .flatten()
                                })
                                .unwrap_or(fty);
                            if let Some(ot) = self
                                .sema
                                .resolve_assoc_type(inner_f, Some(fut_tid), "Output")
                                .or_else(|| {
                                    self.sema.async_futures.get(&inner_f).map(|a| a.output_ty)
                                })
                            {
                                fut_outs.insert(name.clone(), ot);
                            }
                        }
                        if let StmtKind::Let {
                            pat:
                                Pat {
                                    kind: PatKind::Ident { name: pfn, .. },
                                    ..
                                },
                            init:
                                Some(Expr {
                                    kind: ExprKind::Closure { body: pf_body, .. },
                                    ..
                                }),
                            ..
                        } = &sst.kind
                            && pfn == "__poll_fn"
                            && let ExprKind::Block { block: pfb, .. } = &pf_body.kind
                        {
                            for pst in &pfb.stmts {
                                if let StmtKind::Let {
                                    pat:
                                        Pat {
                                            kind: PatKind::Ident { name: vn, .. },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Closure { body: vb, .. },
                                            ..
                                        }),
                                    ..
                                } = &pst.kind
                                    && vn.starts_with('_')
                                    && !vn.starts_with("__")
                                    && !fut_outs.contains_key(vn)
                                    && let ExprKind::Block { block: vblk, .. } = &vb.kind
                                    && let Some(StmtKind::Let {
                                        pat:
                                            Pat {
                                                kind: PatKind::Ident { name: bvar, .. },
                                                ..
                                            },
                                        ..
                                    }) = vblk.stmts.first().map(|s| &s.kind)
                                {
                                    let var_expr = Expr {
                                        kind: ExprKind::Path {
                                            segs: vec![bvar.clone()],
                                            parent_ty_args: Vec::new(),
                                            ty_args: Vec::new(),
                                        },
                                        span: pst.span,
                                    };
                                    if let Some(fty_raw) = self.quick_infer_expr_ty(&var_expr) {
                                        let fty =
                                            self.sema.types.deref_inner(fty_raw).unwrap_or(fty_raw);
                                        let inner_f = self
                                            .sema
                                            .mono_type_origin
                                            .get(&fty)
                                            .and_then(|(g, ma)| {
                                                (Some(*g) == self.sema.core_pin_gid())
                                                    .then(|| {
                                                        ma.first().and_then(|a| match a {
                                                            MonoArg::Type(t) => Some(
                                                                self.sema
                                                                    .types
                                                                    .deref_inner(*t)
                                                                    .unwrap_or(*t),
                                                            ),
                                                            _ => None,
                                                        })
                                                    })
                                                    .flatten()
                                            })
                                            .unwrap_or(fty);
                                        if let Some(ot) = self
                                            .sema
                                            .resolve_assoc_type(inner_f, Some(fut_tid), "Output")
                                            .or_else(|| {
                                                self.sema
                                                    .async_futures
                                                    .get(&inner_f)
                                                    .map(|a| a.output_ty)
                                            })
                                        {
                                            fut_outs.insert(vn.clone(), ot);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && elems.len() == 1
                            && let Some(vname) = path.last()
                            && let Some(&ot) = fut_outs.get(vname)
                        {
                            if matches!(
                                arm.body.kind,
                                ExprKind::Break { .. }
                                    | ExprKind::Return { .. }
                                    | ExprKind::Continue { .. }
                            ) {
                                continue;
                            }
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&elems[0], ot, "");
                            let aty = self.quick_infer_expr_ty(&arm.body);
                            self.hint_env.truncate(mark);
                            if let Some(t) = aty
                                && t != TY_NEVER
                            {
                                return Some(t);
                            }
                        }
                    }
                }
                // Detect `vec![...]` macro expansion or `{ let mut v = Vec::with_capacity(..); v.push(e); v }`.
                if let Some(tail) = &block.tail
                    && let ExprKind::Path { segs, .. } = &tail.kind
                    && segs.len() == 1
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    let vname = &segs[0];
                    let is_vec_init = block.stmts.iter().any(|st| {
                        matches!(
                            &st.kind,
                            StmtKind::Let {
                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                init: Some(Expr { kind: ExprKind::Call { callee, .. }, .. }),
                                ..
                            } if name == vname && matches!(
                                &callee.kind,
                                ExprKind::Path { segs: csegs, .. }
                                if csegs.len() >= 2
                                    && csegs[csegs.len() - 2] == "Vec"
                                    && matches!(csegs.last().map(String::as_str), Some("new" | "with_capacity"))
                            )
                        )
                    });
                    if is_vec_init {
                        let env_mark = self.hint_env.len();
                        for st in &block.stmts {
                            if let StmtKind::Let {
                                pat:
                                    Pat {
                                        kind: PatKind::Ident { name, .. },
                                        ..
                                    },
                                init: Some(ie),
                                ..
                            } = &st.kind
                                && name != vname
                                && let Some(t) = self.quick_infer_expr_ty(ie)
                            {
                                self.hint_env.push((name.clone(), Some(t)));
                            }
                        }
                        let mut inferred_elem: Option<TypeId> = None;
                        for st in &block.stmts {
                            let push_arg = match &st.kind {
                                StmtKind::Expr { expr: se, .. } => match &se.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args: margs,
                                        ..
                                    } if method == "push"
                                        && margs.len() == 1
                                        && is_var_path(receiver, vname) =>
                                    {
                                        Some(&margs[0])
                                    }
                                    ExprKind::If { then_blk, .. } => {
                                        then_blk.stmts.iter().find_map(|ist| match &ist.kind {
                                            StmtKind::Let {
                                                pat:
                                                    Pat {
                                                        kind: PatKind::Ident { name, .. },
                                                        ..
                                                    },
                                                init: Some(ie),
                                                ..
                                            } if name == "__vec_val" => Some(ie),
                                            _ => None,
                                        })
                                    }
                                    ExprKind::While { body, .. } => {
                                        body.stmts.iter().find_map(|wst| match &wst.kind {
                                            StmtKind::Expr { expr: wse, .. } => match &wse.kind {
                                                ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args: margs,
                                                    ..
                                                } if method == "push"
                                                    && margs.len() == 1
                                                    && is_var_path(receiver, vname) =>
                                                {
                                                    Some(&margs[0])
                                                }
                                                _ => None,
                                            },
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                },
                                _ => None,
                            };
                            if let Some(arg) = push_arg
                                && let Some(et) = self.quick_infer_expr_ty(arg).or_else(|| {
                                    if is_untyped_int_expr(arg) {
                                        Some(TY_I32)
                                    } else if is_untyped_float_expr(arg) {
                                        Some(TY_F64)
                                    } else {
                                        None
                                    }
                                })
                            {
                                inferred_elem = Some(et);
                                break;
                            }
                        }
                        if inferred_elem.is_none() {
                            inferred_elem = self.infer_generic_enum_from_push_args(
                                vname,
                                &["push"],
                                &block.stmts,
                                true,
                                expr.span,
                            );
                        }
                        self.hint_env.truncate(env_mark);
                        if let Some(et) = inferred_elem {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                    if self.ctor_hint_depth < 6 {
                        for (si, st) in block.stmts.iter().enumerate() {
                            if let StmtKind::Let {
                                pat:
                                    Pat {
                                        kind:
                                            PatKind::Ident {
                                                name, subpat: None, ..
                                            },
                                        ..
                                    },
                                init: Some(ie),
                                ..
                            } = &st.kind
                                && name == vname
                            {
                                self.ctor_hint_depth += 1;
                                let h = self.infer_collection_ctor_hint(
                                    vname,
                                    ie,
                                    &block.stmts[si + 1..],
                                    Some(tail),
                                    None,
                                    false,
                                );
                                self.ctor_hint_depth -= 1;
                                if let Some(cty) = h {
                                    return Some(cty);
                                }
                                break;
                            }
                        }
                    }
                }
                let env_mark = self.hint_env.len();
                for st in &block.stmts {
                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                        if let Some(bt) = bty {
                            self.push_pat_hint_bindings(pat, bt, "");
                        } else {
                            self.push_pat_shadow_none(pat, "");
                        }
                    }
                }
                let res = if let Some(tail_e) = block.tail.as_deref() {
                    self.quick_infer_expr_ty(tail_e).or_else(|| {
                        // Local `struct S { field: Ty }` inside block (e.g. `get_or_insert_with(|| { struct F { found: Vec<...> } let mut f = F { .. }; f.found })`).
                        let ExprKind::Field {
                            base,
                            field: FieldName::Named(fname),
                        } = &tail_e.kind
                        else {
                            return None;
                        };
                        let ExprKind::Path {
                            segs: bsegs,
                            parent_ty_args: bpta,
                            ty_args: bta,
                        } = &base.kind
                        else {
                            return None;
                        };
                        if bsegs.len() != 1 || !bpta.is_empty() || !bta.is_empty() {
                            return None;
                        }
                        let vname = &bsegs[0];
                        let sname = block.stmts.iter().rev().find_map(|st| {
                            if let StmtKind::Let {
                                pat:
                                    Pat {
                                        kind:
                                            PatKind::Ident {
                                                name, subpat: None, ..
                                            },
                                        ..
                                    },
                                init:
                                    Some(Expr {
                                        kind: ExprKind::StructLit { path, .. },
                                        ..
                                    }),
                                ..
                            } = &st.kind
                                && name == vname
                                && path.len() == 1
                            {
                                Some(path[0].as_str())
                            } else {
                                None
                            }
                        })?;
                        block.stmts.iter().find_map(|st| {
                            if let StmtKind::Item(item) = &st.kind
                                && let ItemKind::Struct(sd) = &item.kind
                                && sd.name == sname
                                && sd.generics.is_empty()
                                && let StructKind::Named(nfs) = &sd.kind
                                && let Some(nf) = nfs.iter().find(|f| f.name == *fname)
                            {
                                self.sema
                                    .resolve_type(&nf.ty, self.mod_id, self.self_ty)
                                    .ok()
                            } else {
                                None
                            }
                        })
                    })
                } else {
                    let has_local_item = block
                        .stmts
                        .iter()
                        .any(|st| matches!(st.kind, StmtKind::Item(_)));
                    let diverges = block.stmts.last().is_some_and(|st| match &st.kind {
                        StmtKind::Expr { expr: last_e, .. } => {
                            matches!(
                                last_e.kind,
                                ExprKind::Return { .. }
                                    | ExprKind::Break { .. }
                                    | ExprKind::Continue { .. }
                                    | ExprKind::Loop { .. }
                                    | ExprKind::Panic { .. }
                            ) || {
                                let lt = self.quick_infer_expr_ty(last_e);
                                lt == Some(TY_NEVER)
                                    || (has_local_item
                                        && lt.is_none()
                                        && matches!(last_e.kind, ExprKind::Call { .. }))
                            }
                        }
                        _ => false,
                    });
                    (!diverges).then_some(TY_UNIT)
                };
                self.hint_env.truncate(env_mark);
                res
            }
            ExprKind::IfLet {
                pat,
                scrutinee: scrut,
                then_blk,
                else_expr,
            } => {
                let env_mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrut) {
                    self.push_pat_hint_bindings(pat, sty, "");
                } else {
                    self.push_pat_shadow_none(pat, "");
                }
                for st in &then_blk.stmts {
                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                        if let Some(bt) = bty {
                            self.push_pat_hint_bindings(pat, bt, "");
                        } else {
                            self.push_pat_shadow_none(pat, "");
                        }
                    }
                }
                let t_res = then_blk
                    .tail
                    .as_deref()
                    .and_then(|e| self.quick_infer_expr_ty(e));
                self.hint_env.truncate(env_mark);
                t_res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.quick_infer_expr_ty(e))
                })
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let env_mark = self.hint_env.len();
                self.push_cond_let_bindings(cond, "");
                for st in &then_blk.stmts {
                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                        if let Some(bt) = bty {
                            self.push_pat_hint_bindings(pat, bt, "");
                        } else {
                            self.push_pat_shadow_none(pat, "");
                        }
                    }
                }
                let t_res = then_blk
                    .tail
                    .as_deref()
                    .and_then(|e| self.quick_infer_expr_ty(e));
                self.hint_env.truncate(env_mark);
                t_res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.quick_infer_expr_ty(e))
                })
            }
            ExprKind::Loop { body, .. } => {
                fn find_break_ty(
                    this: &mut BodyChecker<'_>,
                    stmts: &[Stmt],
                    tail: Option<&Expr>,
                    default_nums: bool,
                ) -> Option<TypeId> {
                    fn in_expr(
                        this: &mut BodyChecker<'_>,
                        e: &Expr,
                        default_nums: bool,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::Break {
                                label: None,
                                value: Some(v),
                            } => this
                                .quick_infer_expr_ty_ex(v, default_nums)
                                .filter(|&t| t != TY_NEVER),
                            ExprKind::Block { block, .. } => find_break_ty(
                                this,
                                &block.stmts,
                                block.tail.as_deref(),
                                default_nums,
                            ),
                            ExprKind::If {
                                cond,
                                then_blk,
                                else_expr,
                            } => {
                                let mark = this.hint_env.len();
                                this.push_cond_let_bindings(cond, "");
                                let r = find_break_ty(
                                    this,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                );
                                this.hint_env.truncate(mark);
                                r.or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| in_expr(this, ee, default_nums))
                                })
                            }
                            ExprKind::IfLet {
                                pat,
                                scrutinee,
                                then_blk,
                                else_expr,
                            } => {
                                let mark = this.hint_env.len();
                                if let Some(sty) =
                                    this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                                {
                                    this.push_pat_hint_bindings(pat, sty, "");
                                } else {
                                    this.push_pat_shadow_none(pat, "");
                                }
                                let r = find_break_ty(
                                    this,
                                    &then_blk.stmts,
                                    then_blk.tail.as_deref(),
                                    default_nums,
                                );
                                this.hint_env.truncate(mark);
                                r.or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| in_expr(this, ee, default_nums))
                                })
                            }
                            ExprKind::Match { scrutinee, arms } => {
                                let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                                for arm in arms {
                                    let mark = this.hint_env.len();
                                    if let Some(st) = sty {
                                        this.push_pat_hint_bindings(&arm.pat, st, "");
                                    } else {
                                        this.push_pat_shadow_none(&arm.pat, "");
                                    }
                                    let r = in_expr(this, &arm.body, default_nums);
                                    this.hint_env.truncate(mark);
                                    if r.is_some() {
                                        return r;
                                    }
                                }
                                None
                            }
                            _ => None,
                        }
                    }
                    let mark = this.hint_env.len();
                    let mut found = None;
                    for st in stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(t) = in_expr(this, expr, default_nums) {
                                    found = Some(t);
                                    break;
                                }
                            }
                            StmtKind::Let {
                                pat,
                                ty,
                                init,
                                else_blk,
                                ..
                            } => {
                                if let Some(eb) = else_blk
                                    && let Some(t) = find_break_ty(
                                        this,
                                        &eb.stmts,
                                        eb.tail.as_deref(),
                                        default_nums,
                                    )
                                {
                                    found = Some(t);
                                    break;
                                }
                                let bty = ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| {
                                            this.quick_infer_expr_ty_ex(ie, default_nums)
                                        })
                                    });
                                if let Some(bt) = bty {
                                    this.push_pat_hint_bindings(pat, bt, "");
                                } else {
                                    this.push_pat_shadow_none(pat, "");
                                }
                            }
                            StmtKind::Item(_) => {}
                        }
                    }
                    if found.is_none()
                        && let Some(t) = tail
                    {
                        found = in_expr(this, t, default_nums);
                    }
                    this.hint_env.truncate(mark);
                    found
                }
                find_break_ty(self, &body.stmts, body.tail.as_deref(), false)
            }
            _ => None,
        }
    }

    /// Push bindings introduced by `let pat = scrutinee` chains (`a && let Some(b) = ...`)
    /// in an `if` or `while` condition into `self.hint_env`.
    pub(super) fn push_cond_let_bindings(&mut self, cond: &Expr, skip_name: &str) {
        match &cond.kind {
            ExprKind::Let { pat, scrutinee } => {
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, skip_name);
                }
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                self.push_cond_let_bindings(lhs, skip_name);
                self.push_cond_let_bindings(rhs, skip_name);
            }
            _ => {}
        }
    }

    /// Infer the type of tuple field `var.field_idx` from usages inside `expr`
    /// (e.g. `h.1.max(s.1)`, `run.1 > cap`, `i += len.1`).
    pub(super) fn scan_expr_for_tuple_field_hint(
        &mut self,
        var: &str,
        field_idx: u32,
        expr: &Expr,
    ) -> Option<TypeId> {
        let is_target_field = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::Field {
                    base,
                    field: FieldName::Index(i),
                } if *i == field_idx && is_var_path(base, var)
            )
        };
        match &expr.kind {
            ExprKind::Binary { op, lhs, rhs } => {
                if matches!(
                    op,
                    BinOpKind::Add
                        | BinOpKind::Sub
                        | BinOpKind::Mul
                        | BinOpKind::Div
                        | BinOpKind::Rem
                        | BinOpKind::BitAnd
                        | BinOpKind::BitOr
                        | BinOpKind::BitXor
                        | BinOpKind::Eq
                        | BinOpKind::Ne
                        | BinOpKind::Lt
                        | BinOpKind::Le
                        | BinOpKind::Gt
                        | BinOpKind::Ge
                ) {
                    if is_target_field(lhs)
                        && let Some(rt) = self.quick_infer_expr_ty(rhs)
                    {
                        return Some(rt);
                    }
                    if is_target_field(rhs)
                        && let Some(lt) = self.quick_infer_expr_ty(lhs)
                    {
                        return Some(lt);
                    }
                }
                self.scan_expr_for_tuple_field_hint(var, field_idx, lhs)
                    .or_else(|| self.scan_expr_for_tuple_field_hint(var, field_idx, rhs))
            }
            ExprKind::Assign { lhs, rhs } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                if is_target_field(rhs)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                {
                    return Some(lt);
                }
                if is_target_field(lhs)
                    && let Some(rt) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(rt);
                }
                self.scan_expr_for_tuple_field_hint(var, field_idx, lhs)
                    .or_else(|| self.scan_expr_for_tuple_field_hint(var, field_idx, rhs))
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if is_target_field(receiver)
                    && args.len() == 1
                    && matches!(
                        method.as_str(),
                        "min"
                            | "max"
                            | "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "saturating_add"
                            | "saturating_sub"
                    )
                    && let Some(at) = self.quick_infer_expr_ty(&args[0])
                {
                    return Some(at);
                }
                self.scan_expr_for_tuple_field_hint(var, field_idx, receiver)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| self.scan_expr_for_tuple_field_hint(var, field_idx, a))
                    })
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => es
                .iter()
                .find_map(|e| self.scan_expr_for_tuple_field_hint(var, field_idx, e)),
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => self
                .scan_stmts_for_tuple_field_hint(
                    var,
                    field_idx,
                    &block.stmts,
                    block.tail.as_deref(),
                ),
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_tuple_field_hint(var, field_idx, cond)
                .or_else(|| {
                    self.scan_stmts_for_tuple_field_hint(
                        var,
                        field_idx,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                    )
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_tuple_field_hint(var, field_idx, e))
                }),
            ExprKind::While { cond, body, .. } => self
                .scan_expr_for_tuple_field_hint(var, field_idx, cond)
                .or_else(|| {
                    self.scan_stmts_for_tuple_field_hint(
                        var,
                        field_idx,
                        &body.stmts,
                        body.tail.as_deref(),
                    )
                }),
            ExprKind::For { iter, body, .. } => self
                .scan_expr_for_tuple_field_hint(var, field_idx, iter)
                .or_else(|| {
                    self.scan_stmts_for_tuple_field_hint(
                        var,
                        field_idx,
                        &body.stmts,
                        body.tail.as_deref(),
                    )
                }),
            ExprKind::Match { scrutinee, arms } => self
                .scan_expr_for_tuple_field_hint(var, field_idx, scrutinee)
                .or_else(|| {
                    arms.iter()
                        .find_map(|a| self.scan_expr_for_tuple_field_hint(var, field_idx, &a.body))
                }),
            ExprKind::Call { callee, args } => self
                .scan_expr_for_tuple_field_hint(var, field_idx, callee)
                .or_else(|| {
                    args.iter()
                        .find_map(|a| self.scan_expr_for_tuple_field_hint(var, field_idx, a))
                }),
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Cast { expr: inner, .. }
            | ExprKind::Try(inner)
            | ExprKind::Field { base: inner, .. } => {
                self.scan_expr_for_tuple_field_hint(var, field_idx, inner)
            }
            ExprKind::Index { base, index } => self
                .scan_expr_for_tuple_field_hint(var, field_idx, base)
                .or_else(|| self.scan_expr_for_tuple_field_hint(var, field_idx, index)),
            _ => None,
        }
    }

    pub(super) fn scan_stmts_for_tuple_field_hint(
        &mut self,
        var: &str,
        field_idx: u32,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        for (si, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let { pat, init, .. } => {
                    if let Some(ie) = init
                        && is_var_path(ie, var)
                        && let PatKind::Tuple {
                            elems,
                            rest_pos: None,
                        } = &pat.kind
                        && let Some(Pat {
                            kind:
                                PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                },
                            ..
                        }) = elems.get(field_idx as usize)
                        && let Some(t) =
                            self.scan_stmts_for_var_hint(bname, &stmts[si + 1..], tail, None)
                    {
                        return Some(t);
                    }
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_for_tuple_field_hint(var, field_idx, ie)
                    {
                        return Some(t);
                    }
                    if pat_binds_name(pat, var) {
                        return None;
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_tuple_field_hint(var, field_idx, expr) {
                        return Some(t);
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        tail.and_then(|t| self.scan_expr_for_tuple_field_hint(var, field_idx, t))
    }

    /// Infer a variable's type when it is passed into a generic struct literal
    /// (`let mut m = Machine { active: &mut active, .. }`) and a subsequent method call
    /// on `m` constrains the struct's generic parameters via argument types / associated
    /// type bounds (`fn push_root<M: Monitor<Data = D>>(&mut self, monitor: &mut M, ..)`).
    fn infer_var_from_generic_struct_let(
        &mut self,
        var: &str,
        holder: &str,
        mgid: GenericTypeId,
        fields: &[(String, Expr)],
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let mgid = self.unwrap_generic_type_alias(mgid);
        let (tpl_mod, tpl_generics, sfields) = {
            let tpl = &self.sema.generic_types[mgid.0 as usize];
            let fs = match &tpl.kind {
                GenericTypeKind::Struct(sd) => match &sd.kind {
                    StructKind::Named(fs) => fs.clone(),
                    _ => return None,
                },
                _ => return None,
            };
            (tpl.mod_id, tpl.generics.clone(), fs)
        };
        let (target_fval, target_fte) = fields.iter().find_map(|(fname, fval)| {
            if !expr_mentions_ident(fval, var) {
                return None;
            }
            let sf = sfields.iter().find(|sf| sf.name == *fname)?;
            Some((fval, sf.ty.clone()))
        })?;
        // Collect method calls `holder.method(args...)` in `rem_stmts` / `tail`.
        fn collect_holder_calls<'b>(
            holder: &str,
            e: &'b Expr,
            out: &mut Vec<(&'b str, &'b [Expr])>,
        ) {
            match &e.kind {
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } => {
                    if is_var_path(receiver, holder) {
                        out.push((method.as_str(), args.as_slice()));
                    }
                    collect_holder_calls(holder, receiver, out);
                    for a in args {
                        collect_holder_calls(holder, a, out);
                    }
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => collect_holder_calls(holder, inner, out),
                ExprKind::Match { scrutinee, arms } => {
                    collect_holder_calls(holder, scrutinee, out);
                    for a in arms {
                        collect_holder_calls(holder, &a.body, out);
                    }
                }
                ExprKind::Block { block, .. }
                | ExprKind::TryBlock { body: block, .. }
                | ExprKind::Loop { body: block, .. } => {
                    for st in &block.stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => collect_holder_calls(holder, expr, out),
                            StmtKind::Let { init: Some(ie), .. } => {
                                collect_holder_calls(holder, ie, out)
                            }
                            _ => {}
                        }
                    }
                    if let Some(t) = block.tail.as_deref() {
                        collect_holder_calls(holder, t, out);
                    }
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_holder_calls(holder, cond, out);
                    for st in &then_blk.stmts {
                        if let StmtKind::Expr { expr, .. } = &st.kind {
                            collect_holder_calls(holder, expr, out);
                        }
                    }
                    if let Some(t) = then_blk.tail.as_deref() {
                        collect_holder_calls(holder, t, out);
                    }
                    if let Some(ee) = else_expr {
                        collect_holder_calls(holder, ee, out);
                    }
                }
                _ => {}
            }
        }
        let mut calls = Vec::new();
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => collect_holder_calls(holder, expr, &mut calls),
                StmtKind::Let { init: Some(ie), .. } => {
                    collect_holder_calls(holder, ie, &mut calls)
                }
                _ => {}
            }
        }
        if let Some(t) = tail {
            collect_holder_calls(holder, t, &mut calls);
        }
        if calls.is_empty() {
            return None;
        }
        // Unify struct generic params from sibling fields first (e.g. `host: &mut CtfeHost`).
        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
        for (fname, fval) in fields {
            if expr_mentions_ident(fval, var) {
                continue;
            }
            if let Some(sf) = sfields.iter().find(|sf| sf.name == *fname)
                && let Some(aty) = self.quick_infer_expr_ty(fval)
            {
                self.sema.unify_type_expr(
                    &sf.ty,
                    aty,
                    &tpl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    None,
                );
            }
        }
        // Scan inherent generic impls for `mgid` matching any collected call.
        self.sema.sync_generic_impl_index();
        for (mname, margs) in calls {
            let cand_gis: Vec<(usize, usize)> = self
                .sema
                .generic_impl_by_gid_method
                .get(&(mgid, String::from(mname)))
                .cloned()
                .unwrap_or_default();
            for (idx, item_idx) in cand_gis {
                let imp_mod = self.sema.generic_impls[idx].mod_id;
                let imp_block = self.sema.generic_impls[idx].block.clone();
                let ItemKind::Fn(fdecl) = &imp_block.items[item_idx].kind else {
                    continue;
                };
                let fdecl = fdecl.clone();
                let typed_params: Vec<TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { pat, ty, .. }
                            if !matches!(
                                &pat.kind,
                                PatKind::Ident { name: pn, .. } if pn == "self"
                            ) =>
                        {
                            Some(ty.clone())
                        }
                        _ => None,
                    })
                    .collect();
                if typed_params.len() != margs.len() {
                    continue;
                }
                let mut all_gens = imp_block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut m_types = inf_types.clone();
                let mut m_consts = inf_consts.clone();
                for (a, pte) in margs.iter().zip(typed_params.iter()) {
                    if let Some(aty) = self.quick_infer_expr_ty(a) {
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &all_gens,
                            &mut m_types,
                            &mut m_consts,
                            imp_mod,
                            None,
                        );
                    }
                }
                // Propagate associated-type bounds such as `M: Monitor<Data = D>`.
                for gp in &all_gens {
                    if let GenericParam::Type {
                        name: gname,
                        assoc_bounds,
                        ..
                    } = gp
                        && let Some(&concrete_ty) = m_types.get(gname)
                    {
                        for (tpath, aname, rhs_te) in assoc_bounds {
                            let req_tid = self.sema.resolve_trait_path(tpath, imp_mod);
                            if let Some(assoc_ty) =
                                self.sema.resolve_assoc_type(concrete_ty, req_tid, aname)
                            {
                                self.sema.unify_type_expr(
                                    rhs_te,
                                    assoc_ty,
                                    &all_gens,
                                    &mut m_types,
                                    &mut m_consts,
                                    imp_mod,
                                    None,
                                );
                            }
                        }
                    }
                }
                // Map impl target args back to the struct's generic parameter names.
                let mut struct_types = inf_types.clone();
                if let TypeExprKind::Path { args: targs, .. } = &imp_block.target.kind {
                    for (gp, ta) in tpl_generics.iter().zip(targs.iter()) {
                        if let (GenericParam::Type { name: sg, .. }, GenericArg::Type(te)) =
                            (gp, ta)
                            && let Some(rt) =
                                self.try_resolve_under(te, imp_mod, None, None, &m_types, &m_consts)
                        {
                            struct_types.entry(sg.clone()).or_insert(rt);
                        }
                    }
                }
                if let Some(fty) = self.try_resolve_under(
                    &target_fte,
                    tpl_mod,
                    None,
                    None,
                    &struct_types,
                    &inf_consts,
                ) && let Some(t) = self.unwrap_var_use(target_fval, var, fty)
                {
                    return Some(t);
                }
            }
        }
        None
    }
}

fn cond_let_binds_name(cond: &Expr, name: &str) -> bool {
    match &cond.kind {
        ExprKind::Let { pat, .. } => pat_binds_name(pat, name),
        ExprKind::Binary {
            op: BinOpKind::LogAnd,
            lhs,
            rhs,
        } => cond_let_binds_name(lhs, name) || cond_let_binds_name(rhs, name),
        _ => false,
    }
}

pub(super) fn is_some_untyped_num(e: &Expr) -> bool {
    if let ExprKind::Call { callee, args } = &e.kind
        && args.len() == 1
        && let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        && parent_ty_args.is_empty()
        && ty_args.is_empty()
        && segs.last().map(String::as_str) == Some("Some")
    {
        is_untyped_int_expr(&args[0]) || is_untyped_float_expr(&args[0])
    } else {
        false
    }
}
