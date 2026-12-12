//! Generic function, method, and associated-function inference and instantiation.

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
    expr_has_untyped_num_lit, expr_is_closure_like, is_bare_none_path, is_untyped_int_expr,
    is_untyped_num_lit, replace_self_type_expr, subst_param_assoc_in_type_expr,
    type_expr_has_infer, type_expr_mentions_ident,
};

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn unsized_slice_field_hint(
        &mut self,
        field_ty: &TypeExpr,
        gid: GenericTypeId,
        generics: &[GenericParam],
        tpl_mod: usize,
        expected: Option<TypeId>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let exp = expected?;
        let (og, margs) = self.sema.mono_type_origin.get(&exp)?;
        if *og != gid {
            return None;
        }
        let mut exp_types = inf_types.clone();
        for (gp, ma) in generics.iter().zip(margs.iter()) {
            if let (GenericParam::Type { name, .. }, MonoArg::Type(tid)) = (gp, ma) {
                exp_types.entry(name.clone()).or_insert(*tid);
            }
        }
        self.try_resolve_under(field_ty, tpl_mod, None, None, &exp_types, inf_consts)
            .filter(|&t| matches!(self.sema.types.get(t), TypeKind::Slice(_)))
    }

    pub(super) fn seed_from_expected_generic(
        &mut self,
        gid: GenericTypeId,
        generics: &[GenericParam],
        expected: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
    ) {
        let Some(exp) = expected else {
            if let Some((mut pr_mod, mut pr_te, pr_subst)) = self.partial_rpit_ret.clone() {
                let pushed = if let Some(sub) = pr_subst {
                    self.sema.push_subst(sub);
                    true
                } else {
                    false
                };
                for _ in 0..4 {
                    let TypeExprKind::Path { segs, args } = &pr_te.kind else {
                        break;
                    };
                    let Some(resolved_gid) = self.sema.resolve_generic_type_path(segs, pr_mod)
                    else {
                        break;
                    };
                    if resolved_gid == gid {
                        for (gp, ga) in generics.iter().zip(args.iter()) {
                            if let (GenericParam::Type { name, .. }, GenericArg::Type(te)) =
                                (gp, ga)
                                && !type_expr_has_infer(te)
                                && !inf_types.contains_key(name)
                                && let Ok(tid) = self.sema.resolve_type(te, pr_mod, self.self_ty)
                            {
                                inf_types.insert(name.clone(), tid);
                            }
                        }
                        break;
                    }
                    let tpl = self.sema.generic_types[resolved_gid.0 as usize].clone();
                    if let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) = tpl.kind {
                        pr_mod = tpl.mod_id;
                        pr_te = aliased;
                        continue;
                    }
                    break;
                }
                if pushed {
                    self.sema.pop_subst();
                }
            }
            if let Some(pt_ty) = self.provisional_try_ret
                && Some(gid) == self.sema.core_result_gid()
                && let Some((og, margs)) = self.sema.mono_type_origin.get(&pt_ty).cloned()
                && og == gid
                && let (Some(GenericParam::Type { name, .. }), Some(MonoArg::Type(err_ty))) =
                    (generics.get(1), margs.get(1))
            {
                inf_types.entry(name.clone()).or_insert(*err_ty);
            }
            if let Some(ok_ty) = self.provisional_result_ok
                && Some(gid) == self.sema.core_result_gid()
                && let Some(GenericParam::Type { name, .. }) = generics.first()
            {
                inf_types.entry(name.clone()).or_insert(ok_ty);
            }
            return;
        };
        let Some((og, margs)) = self.sema.mono_type_origin.get(&exp).cloned() else {
            return;
        };
        if og != gid {
            return;
        }
        for (gp, ma) in generics.iter().zip(margs.iter()) {
            match (gp, ma) {
                (GenericParam::Type { name, .. }, MonoArg::Type(tid))
                    if !(self.sema.types.is_unsized(exp) && self.sema.types.is_unsized(*tid)) =>
                {
                    inf_types.entry(name.clone()).or_insert(*tid);
                }
                (GenericParam::Const { name, ty, .. }, MonoArg::Const(val))
                    if !inf_consts.contains_key(name) =>
                {
                    let cty = self
                        .sema
                        .resolve_type(ty, tpl_mod, None)
                        .unwrap_or(TY_USIZE);
                    inf_consts.insert(name.clone(), (*val, cty));
                }
                _ => {}
            }
        }
    }

    pub(super) fn bind_explicit_generic_args(
        &mut self,
        generics: &[GenericParam],
        explicit: &[GenericArg],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        span: Span,
    ) -> Result<(), RustError> {
        if explicit.len() > generics.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "expected at most {} generic argument(s), found {}",
                    generics.len(),
                    explicit.len()
                ),
            ));
        }
        for (gp, arg) in generics.iter().zip(explicit.iter()) {
            match gp {
                GenericParam::Type { name, .. } => {
                    if let GenericArg::Type(te) = arg
                        && type_expr_has_infer(te)
                    {
                        continue;
                    }
                    let tid =
                        self.sema
                            .eval_generic_type_arg(arg, self.mod_id, self.self_ty, span)?;
                    inf_types.insert(name.clone(), tid);
                }
                GenericParam::Const { name, ty, .. } => {
                    if matches!(
                        arg,
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Infer,
                            ..
                        })
                    ) {
                        continue;
                    }
                    let cty = self.sema.resolve_type(ty, tpl_mod, None)?;
                    let val = self.sema.eval_generic_const_arg(
                        arg,
                        cty,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    inf_consts.insert(name.clone(), (val, cty));
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_generic_arg_expr(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        hint: Option<TypeId>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Result<HirExpr, RustError> {
        if hint.is_none() {
            match (&pte.kind, &arg.kind) {
                (
                    TypeExprKind::Ref { inner: arr_te, .. },
                    ExprKind::Unary {
                        op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                        expr: inner_a,
                    },
                ) if matches!(arr_te.kind, TypeExprKind::Array(..)) => {
                    if let TypeExprKind::Array(el_te, _) = &arr_te.kind
                        && let Some(el_ty) = self.try_resolve_under(
                            el_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        let slice_hint = self.sema.types.intern_slice(el_ty);
                        let hi = self.check_expr(inner_a, Some(slice_hint))?;
                        let ref_ty = self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, hi.ty);
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: *op,
                                expr: Box::new(hi),
                            },
                            ty: ref_ty,
                            span: arg.span,
                        });
                    }
                }
                (TypeExprKind::Array(el_te, _), _) => {
                    if let Some(el_ty) = self.try_resolve_under(
                        el_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ) {
                        let slice_hint = self.sema.types.intern_slice(el_ty);
                        return self.check_expr(arg, Some(slice_hint));
                    }
                }
                _ => {}
            }
        }
        self.check_expr(arg, hint)
    }

    #[allow(clippy::too_many_arguments)]
    fn infer_dyn_wrapper_arg_hint(&mut self, arg: &Expr, dst_ty: TypeId) -> Option<TypeId> {
        // Peel single-arg wrapper constructors like `NoDrop::new(inner)` against `NoDrop<dst_sub>`.
        if let ExprKind::Call { callee, args } = &arg.kind
            && args.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && let Some((dst_gid, dst_margs)) = self.sema.mono_type_origin.get(&dst_ty).cloned()
            && dst_gid == gid
            && dst_margs.len() == 1
            && let MonoArg::Type(dst_sub) = dst_margs[0]
            && let Some(inner_hint) = self.infer_dyn_wrapper_arg_hint(&args[0], dst_sub)
        {
            return self
                .sema
                .instantiate_generic_type_mono(gid, vec![MonoArg::Type(inner_hint)], arg.span)
                .ok();
        }
        // `iter::empty()` coerced into `dyn Iterator<Item = T>` / `dyn SubTrait` with `Item = T`.
        let leaf = self.sema.types.peel_single_field_wrappers(dst_ty);
        if let TypeKind::DynTrait(dt) = self.sema.types.get(leaf).clone()
            && let Some(&(_, item_ty)) = dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
            && let ExprKind::Call { callee, args } = &arg.kind
            && args.is_empty()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && segs.last().map(String::as_str) == Some("empty")
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && let Some(empty_gid) = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("iter"),
                    String::from("Empty"),
                ],
                self.mod_id,
            )
        {
            return self
                .sema
                .instantiate_generic_type_mono(empty_gid, vec![MonoArg::Type(item_ty)], arg.span)
                .ok();
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_range_from_range_bounds_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let is_bound_tuple = if let ExprKind::Tuple(es) = &arg.kind
            && es.len() == 2
        {
            let is_bound_expr = |e: &Expr| -> bool {
                match &e.kind {
                    ExprKind::Call { callee, args } if args.len() == 1 => {
                        matches!(
                            &callee.kind,
                            ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } if parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && matches!(
                                    segs.last().map(String::as_str),
                                    Some("Included" | "Excluded")
                                )
                        )
                    }
                    ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } => {
                        parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && segs.last().map(String::as_str) == Some("Unbounded")
                    }
                    _ => false,
                }
            };
            is_bound_expr(&es[0]) && is_bound_expr(&es[1])
        } else {
            false
        };
        if is_bound_tuple {
            let TypeExprKind::Path { segs, args } = &pte.kind else {
                return None;
            };
            if segs.len() != 1 || !args.is_empty() {
                return None;
            }
            let pname = &segs[0];
            let bgid = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("ops"),
                    String::from("Bound"),
                ],
                self.mod_id,
            )?;
            for gp in generics {
                if let GenericParam::Type {
                    name,
                    trait_bound_args,
                    ..
                } = gp
                    && name == pname
                {
                    for (tpath, targs) in trait_bound_args {
                        if matches!(
                            tpath.last().map(String::as_str),
                            Some("RangeBounds" | "SampleRange")
                        ) && let Some(GenericArg::Type(idx_te)) = targs.first()
                            && let Some(idx_ty) = self.try_resolve_under(
                                idx_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                            )
                            && let Ok(bty) = self.sema.instantiate_generic_type_mono(
                                bgid,
                                vec![MonoArg::Type(idx_ty)],
                                arg.span,
                            )
                        {
                            return Some(self.sema.types.intern_tuple(vec![bty, bty]));
                        }
                    }
                }
            }
            return None;
        }
        let ExprKind::Range {
            start,
            end,
            inclusive,
        } = &arg.kind
        else {
            return None;
        };
        let range_name = match (start.is_some(), end.is_some(), *inclusive) {
            (true, true, false) => "Range",
            (true, true, true) => "RangeInclusive",
            (true, false, false) => "RangeFrom",
            (false, true, false) => "RangeTo",
            (false, true, true) => "RangeToInclusive",
            (false, false, false) => return None,
            _ => return None,
        };
        let TypeExprKind::Path { segs, args } = &pte.kind else {
            return None;
        };
        if segs.len() != 1 || !args.is_empty() {
            return None;
        }
        let pname = &segs[0];
        let rgid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("ops"),
                String::from(range_name),
            ],
            self.mod_id,
        )?;
        for gp in generics {
            if let GenericParam::Type {
                name,
                trait_bounds,
                trait_bound_args,
                ..
            } = gp
                && name == pname
            {
                for (tpath, targs) in trait_bound_args {
                    if matches!(
                        tpath.last().map(String::as_str),
                        Some("RangeBounds" | "SampleRange")
                    ) && let Some(GenericArg::Type(idx_te)) = targs.first()
                        && let Some(idx_ty) = self.try_resolve_under(
                            idx_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(idx_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                }
                let untyped_endpoints = start.as_deref().is_none_or(is_untyped_int_expr)
                    && end.as_deref().is_none_or(is_untyped_int_expr);
                if untyped_endpoints
                    && !trait_bounds.is_empty()
                    && let Ok(range_i32) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(TY_I32)],
                        arg.span,
                    )
                    && let Ok(range_usize) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(TY_USIZE)],
                        arg.span,
                    )
                {
                    for bpath in trait_bounds {
                        let Some(btid) = self.sema.resolve_trait_path(bpath, tpl_mod) else {
                            continue;
                        };
                        let mut btargs = Vec::new();
                        if let Some((_, gargs)) =
                            trait_bound_args.iter().find(|(tp, _)| tp == bpath)
                        {
                            for ga in gargs {
                                if let GenericArg::Type(te) = ga
                                    && let Some(t) = self.try_resolve_under(
                                        te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                                    )
                                {
                                    btargs.push(t);
                                }
                            }
                        }
                        if !self
                            .sema
                            .type_implements_trait_with_args(range_i32, btid, &btargs)
                            && self
                                .sema
                                .type_implements_trait_with_args(range_usize, btid, &btargs)
                        {
                            return Some(range_usize);
                        }
                    }
                }
            }
        }
        None
    }

    pub(super) fn infer_iter_expr_hint(&mut self, arg: &Expr, item_ty: TypeId) -> Option<TypeId> {
        match &arg.kind {
            ExprKind::Array(es)
                if es.is_empty() || es.iter().any(super::ast_util::expr_needs_inference_hint) =>
            {
                Some(self.sema.types.intern_array(item_ty, es.len() as u64))
            }
            ExprKind::ArrayRepeat { value, count }
                if super::ast_util::expr_needs_inference_hint(value) =>
            {
                let (cv, _) = self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()?;
                let n = cv.as_i128().filter(|&n| n >= 0)? as u64;
                Some(self.sema.types.intern_array(item_ty, n))
            }
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                if let ExprKind::Array(es) = &inner.kind
                    && let TypeKind::Ref { inner: elem_ty, .. } = *self.sema.types.get(item_ty)
                    && (es.is_empty() || es.iter().any(super::ast_util::expr_needs_inference_hint))
                {
                    let arr = self.sema.types.intern_array(elem_ty, es.len() as u64);
                    return Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, arr));
                }
                None
            }
            ExprKind::MethodCall { method, args, .. }
                if method == "then_some" && args.len() == 1 =>
            {
                let ogid = self.sema.core_option_gid()?;
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::MethodCall { method, .. }
                if matches!(method.as_str(), "map" | "filter_map") =>
            {
                let it_tid = self.sema.core_trait_id("iter", "Iterator")?;
                Some(self.sema.types.intern_dyn_trait(DynTraitType {
                    trait_id: it_tid.0 as usize,
                    name: String::from("Iterator"),
                    type_args: Vec::new(),
                    assoc_bindings: vec![(String::from("Item"), item_ty)],
                    fn_sig: None,
                }))
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } if self.sema.types.is_int(item_ty)
                && start.as_deref().is_none_or(is_untyped_int_expr)
                && end.as_deref().is_none_or(is_untyped_int_expr) =>
            {
                let rname = match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => "Range",
                    (true, true, true) => "RangeInclusive",
                    (true, false, false) => "RangeFrom",
                    (false, true, false) => "RangeTo",
                    (false, true, true) => "RangeToInclusive",
                    _ => return None,
                };
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from(rname),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(item_ty)], arg.span)
                    .ok()
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && ty_args.is_empty()
                {
                    let last = segs.last().map(String::as_str);
                    if args.len() == 1
                        && last == Some("Some")
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    if args.len() <= 1
                        && segs.len() >= 2
                        && segs[segs.len() - 2] == "Vec"
                        && ((args.is_empty() && last == Some("new"))
                            || (args.len() == 1 && last == Some("with_capacity")))
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                    let iter_struct = match (last, args.len()) {
                        (Some("repeat"), 1) => Some("Repeat"),
                        (Some("repeat_n"), 2) => Some("RepeatN"),
                        (Some("once"), 1) => Some("Once"),
                        (Some("empty"), 0) => Some("Empty"),
                        _ => None,
                    };
                    if let Some(sname) = iter_struct
                        && let Some(gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("iter"),
                                String::from(sname),
                            ],
                            self.mod_id,
                        )
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(item_ty)],
                                arg.span,
                            )
                            .ok();
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                ..
            } if ty_args.is_empty() => {
                let wrap = match method.as_str() {
                    "take" => Some("Take"),
                    "skip" => Some("Skip"),
                    "rev" => Some("Rev"),
                    "cycle" => Some("Cycle"),
                    "peekable" => Some("Peekable"),
                    "fuse" => Some("Fuse"),
                    _ => None,
                }?;
                let inner_ty = self.infer_iter_expr_hint(receiver, item_ty)?;
                let gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("iter"),
                        String::from(wrap),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(gid, vec![MonoArg::Type(inner_ty)], arg.span)
                    .ok()
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_empty_vec_from_into_iter_bound(
        &mut self,
        arg: &Expr,
        pte: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let TypeExprKind::Path { segs, args } = &pte.kind else {
            return None;
        };
        if segs.len() != 1 || !args.is_empty() {
            return None;
        }
        let pname = &segs[0];
        let vgid = self.sema.core_vec_gid()?;
        let is_vec_new = match &arg.kind {
            ExprKind::Call { callee, args } if args.len() <= 1 => match &callee.kind {
                ExprKind::Path { segs, ty_args, .. } => {
                    ty_args.is_empty()
                        && segs.len() >= 2
                        && segs[segs.len() - 2] == "Vec"
                        && ((args.is_empty() && segs.last().map(String::as_str) == Some("new"))
                            || (args.len() == 1
                                && segs.last().map(String::as_str) == Some("with_capacity")))
                }
                _ => false,
            },
            _ => false,
        };
        for gp in generics {
            if let GenericParam::Type {
                name,
                trait_bound_args,
                assoc_bounds,
                ..
            } = gp
                && name == pname
            {
                for (tpath, aname, rhs_ty) in assoc_bounds {
                    if aname == "Item"
                        && tpath
                            .last()
                            .is_some_and(|s| s == "IntoIterator" || s == "Iterator")
                        && let Some(item_ty) = self.try_resolve_under(
                            rhs_ty, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                        && let Some(hint) = self.infer_iter_expr_hint(arg, item_ty)
                    {
                        return Some(hint);
                    }
                }
                if !is_vec_new {
                    continue;
                }
                for (tpath, targs) in trait_bound_args {
                    let tlast = tpath.last().map(String::as_str);
                    if matches!(tlast, Some("Into" | "AsRef"))
                        && let Some(GenericArg::Type(target_te)) = targs.first()
                        && let Some(target_ty) = self.try_resolve_under(
                            target_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )
                    {
                        if self.sema.vec_elem_ty(target_ty).is_some() {
                            return Some(target_ty);
                        }
                        let elem_opt = match self.sema.types.get(target_ty).clone() {
                            TypeKind::Slice(e) => Some(e),
                            _ => self.sema.box_inner_ty(target_ty).and_then(|bi| {
                                match self.sema.types.get(bi) {
                                    TypeKind::Slice(e) => Some(*e),
                                    _ => None,
                                }
                            }),
                        };
                        if let Some(elem_ty) = elem_opt
                            && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem_ty)],
                                arg.span,
                            )
                        {
                            return Some(vt);
                        }
                    }
                }
            }
        }
        None
    }

    pub(super) fn expand_type_alias_for_unify(
        &mut self,
        mut cur_mod: usize,
        mut cur_te: TypeExpr,
    ) -> (usize, TypeExpr) {
        fn subst_te(te: &TypeExpr, map: &BTreeMap<String, TypeExpr>) -> TypeExpr {
            let kind = match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.len() == 1
                        && args.is_empty()
                        && let Some(rep) = map.get(&segs[0])
                    {
                        return rep.clone();
                    }
                    let new_args = args
                        .iter()
                        .map(|a| match a {
                            GenericArg::Type(t) => GenericArg::Type(subst_te(t, map)),
                            GenericArg::Const(e) => GenericArg::Const(e.clone()),
                        })
                        .collect();
                    TypeExprKind::Path {
                        segs: segs.clone(),
                        args: new_args,
                    }
                }
                TypeExprKind::Tuple(es) => {
                    TypeExprKind::Tuple(es.iter().map(|e| subst_te(e, map)).collect())
                }
                TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
                    mutable: *mutable,
                    inner: Box::new(subst_te(inner, map)),
                },
                TypeExprKind::Ptr { mutable, inner } => TypeExprKind::Ptr {
                    mutable: *mutable,
                    inner: Box::new(subst_te(inner, map)),
                },
                TypeExprKind::Slice(inner) => TypeExprKind::Slice(Box::new(subst_te(inner, map))),
                TypeExprKind::Array(el, len) => {
                    TypeExprKind::Array(Box::new(subst_te(el, map)), len.clone())
                }
                other => other.clone(),
            };
            TypeExpr {
                kind,
                span: te.span,
            }
        }
        for _ in 0..4 {
            let TypeExprKind::Path { segs, args } = &cur_te.kind else {
                break;
            };
            let Some(gid) = self.sema.resolve_generic_type_path(segs, cur_mod) else {
                break;
            };
            let tpl = self.sema.generic_types[gid.0 as usize].clone();
            let crate::rust::sema::generics::GenericTypeKind::Alias(aliased) = tpl.kind else {
                break;
            };
            let mut map = BTreeMap::new();
            for (gp, ga) in tpl.generics.iter().zip(args.iter()) {
                if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) = (gp, ga) {
                    map.insert(name.clone(), ate.clone());
                }
            }
            cur_mod = tpl.mod_id;
            cur_te = subst_te(&aliased, &map);
        }
        (cur_mod, cur_te)
    }

    pub(super) fn try_resolve_under(
        &mut self,
        te: &TypeExpr,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
    ) -> Option<TypeId> {
        let mut subst = base_subst.cloned().unwrap_or_default();
        for (k, &v) in inf_types {
            subst.types.insert(k.clone(), v);
        }
        for (k, &v) in inf_consts {
            subst.consts.insert(k.clone(), v);
        }
        let saved = core::mem::take(&mut self.sema.subst_stack);
        self.sema.subst_stack.push(subst);
        let res = self.sema.resolve_type(te, tpl_mod, tpl_self).ok();
        self.sema.subst_stack = saved;
        res
    }

    pub(super) fn finalize_generic_bindings(
        &mut self,
        item_name: &str,
        generics: &[GenericParam],
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        span: Span,
    ) -> Result<(SubstEnv, Vec<MonoArg>), RustError> {
        let mut inf_types = inf_types.clone();
        let mut inf_consts = inf_consts.clone();
        // Propagate associated-type bounds such as `I: IntoIterator<Item = S>`.
        for _ in 0..3 {
            let mut progress = false;
            for gp in generics {
                if let GenericParam::Type {
                    name, assoc_bounds, ..
                } = gp
                    && !assoc_bounds.is_empty()
                    && let Some(&concrete_ty) = inf_types.get(name)
                {
                    for (tpath, assoc_name, rhs_ty) in assoc_bounds {
                        let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                        if let Some(proj_ty) =
                            self.sema
                                .resolve_assoc_type(concrete_ty, req_tid, assoc_name)
                        {
                            let before = inf_types.len();
                            self.sema.unify_type_expr(
                                rhs_ty,
                                proj_ty,
                                generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl_mod,
                                None,
                            );
                            if inf_types.len() > before {
                                progress = true;
                            }
                        }
                    }
                }
            }
            if !progress {
                break;
            }
        }
        let mut subst = SubstEnv::default();
        let mut mono_args = Vec::with_capacity(generics.len());
        for gp in generics {
            match gp {
                GenericParam::Type { name, default, .. } => {
                    let tid = if let Some(&t) = inf_types.get(name) {
                        t
                    } else if let Some(def_ty) = default {
                        self.sema.push_subst(subst.clone());
                        let res = self.sema.resolve_type(def_ty, tpl_mod, None);
                        self.sema.pop_subst();
                        res?
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot infer generic type parameter `{name}` for `{item_name}`"
                            ),
                        ));
                    };
                    subst.types.insert(name.clone(), tid);
                    mono_args.push(MonoArg::Type(tid));
                }
                GenericParam::Const {
                    name, ty, default, ..
                } => {
                    self.sema.push_subst(subst.clone());
                    let cty_res = self.sema.resolve_type(ty, tpl_mod, None);
                    self.sema.pop_subst();
                    let cty = cty_res?;
                    let val = if let Some(&(v, _)) = inf_consts.get(name) {
                        v
                    } else if let Some(def_expr) = default {
                        self.sema.push_subst(subst.clone());
                        let res = self
                            .sema
                            .eval_const_expr(def_expr, Some(cty), tpl_mod, None);
                        self.sema.pop_subst();
                        let (cv, _) = res?;
                        cv.as_i128().ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                def_expr.span,
                                "const generic default must be integer, bool, or char",
                            )
                        })?
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot infer const generic parameter `{name}` for `{item_name}`"
                            ),
                        ));
                    };
                    subst.consts.insert(name.clone(), (val, cty));
                    mono_args.push(MonoArg::Const(val));
                }
            }
        }
        Ok((subst, mono_args))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn closure_hint_for_param(
        &mut self,
        param_te: &TypeExpr,
        generics: &[GenericParam],
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &BTreeMap<String, TypeId>,
        inf_consts: &BTreeMap<String, (i128, TypeId)>,
        ret_expected: Option<(&TypeExpr, TypeId)>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let unwrapped = match &param_te.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => param_te,
        };
        match &unwrapped.kind {
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                let pname = &segs[0];
                if let Some(fb) = generics.iter().find_map(|g| match g {
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == pname => Some(fb),
                    _ => None,
                }) {
                    let mut params = Vec::with_capacity(fb.params.len());
                    for p in &fb.params {
                        let pt = self.try_resolve_under(
                            p, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        )?;
                        params.push(pt);
                    }
                    let mut ret = match &fb.ret {
                        None => Some(TY_UNIT),
                        Some(r_te) => self.try_resolve_under(
                            r_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                        ),
                    };
                    if ret.is_none()
                        && let Some((decl_ret, exp_ty)) = ret_expected
                        && let TypeKind::DynTrait(dt) = self
                            .sema
                            .types
                            .get(self.sema.types.peel_single_field_wrappers(exp_ty))
                            .clone()
                        && let Some(&(_, item_ty)) =
                            dt.assoc_bindings.iter().find(|(n, _)| n == "Item")
                        && let TypeExprKind::Path { segs: rsegs, .. } = &decl_ret.kind
                    {
                        match rsegs.last().map(String::as_str) {
                            Some("Map") => ret = Some(item_ty),
                            Some("FilterMap") => {
                                if let Some(ogid) = self.sema.core_option_gid()
                                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                        ogid,
                                        vec![MonoArg::Type(item_ty)],
                                        param_te.span,
                                    )
                                {
                                    ret = Some(ot);
                                }
                            }
                            _ => {}
                        }
                    }
                    return Some((params, ret));
                }
                // Check blanket trait impls with a `Fn*` bound (e.g. `impl<F: FnOnce(TokenMarker) -> T> Peek for F`).
                let tbounds: Vec<Vec<String>> = generics
                    .iter()
                    .find_map(|g| match g {
                        GenericParam::Type {
                            name, trait_bounds, ..
                        } if name == pname => Some(trait_bounds.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                for tb in &tbounds {
                    let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod) else {
                        continue;
                    };
                    let n_ti = self.sema.trait_impls.len();
                    for idx in 0..n_ti {
                        if self.sema.trait_impls[idx].trait_id != Some(req_tid) {
                            continue;
                        }
                        let imp_mod = self.sema.trait_impls[idx].mod_id;
                        let imp_generics = self.sema.trait_impls[idx].block.generics.clone();
                        let imp_target = self.sema.trait_impls[idx].block.target.clone();
                        let TypeExprKind::Path {
                            segs: tsegs,
                            args: targs,
                        } = &imp_target.kind
                        else {
                            continue;
                        };
                        if tsegs.len() != 1 || !targs.is_empty() {
                            continue;
                        }
                        let bname = &tsegs[0];
                        if let Some(fb) = imp_generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == bname => Some(fb.clone()),
                            _ => None,
                        }) {
                            let mut params = Vec::with_capacity(fb.params.len());
                            let mut ok = true;
                            for p in &fb.params {
                                if let Ok(pt) = self.sema.resolve_type(p, imp_mod, None) {
                                    params.push(pt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            if ok && !params.is_empty() {
                                let mut ret = fb
                                    .ret
                                    .as_deref()
                                    .and_then(|r| self.sema.resolve_type(r, imp_mod, None).ok());
                                if ret.is_none()
                                    && let Some(r_te) = fb.ret.as_deref()
                                    && let Some((decl_ret, exp_ty)) = ret_expected
                                {
                                    let mut assoc_map = BTreeMap::new();
                                    for item in &self.sema.trait_impls[idx].block.items {
                                        if let ItemKind::TypeAlias { name, ty, .. } = &item.kind {
                                            assoc_map.insert(name.clone(), ty.clone());
                                        }
                                    }
                                    if !assoc_map.is_empty() {
                                        let (unify_mod, exp_ret_te) = self
                                            .expand_type_alias_for_unify(tpl_mod, decl_ret.clone());
                                        let rewritten = subst_param_assoc_in_type_expr(
                                            &exp_ret_te,
                                            pname,
                                            &assoc_map,
                                        );
                                        let mut imp_inf_types = BTreeMap::new();
                                        let mut imp_inf_consts = BTreeMap::new();
                                        self.sema.unify_type_expr(
                                            &rewritten,
                                            exp_ty,
                                            &imp_generics,
                                            &mut imp_inf_types,
                                            &mut imp_inf_consts,
                                            unify_mod,
                                            None,
                                        );
                                        if !imp_inf_types.is_empty() || !imp_inf_consts.is_empty() {
                                            ret = self.try_resolve_under(
                                                r_te,
                                                imp_mod,
                                                None,
                                                None,
                                                &imp_inf_types,
                                                &imp_inf_consts,
                                            );
                                        }
                                    }
                                }
                                return Some((params, ret));
                            }
                        }
                    }
                }
                None
            }
            TypeExprKind::FnPtr { params, ret, .. } => {
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    let pt = self.try_resolve_under(
                        p, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    )?;
                    ps.push(pt);
                }
                let r = match ret {
                    None => Some(TY_UNIT),
                    Some(r_te) => self.try_resolve_under(
                        r_te, tpl_mod, tpl_self, base_subst, inf_types, inf_consts,
                    ),
                };
                Some((ps, r))
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn call_generic_fn_or_method(
        &mut self,
        key: MonoFnKey,
        tpl_mod: usize,
        tpl_file: FileId,
        self_ty: Option<TypeId>,
        impl_generics: &[GenericParam],
        impl_subst: Option<&SubstEnv>,
        decl: &FnDecl,
        attrs: &[Attr],
        explicit_ty_args: &[GenericArg],
        self_recv: Option<(HirExpr, Span)>,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let self_param_info = decl.params.iter().find_map(|p| match p {
            FnParam::SelfParam { is_ref, is_mut, .. } => Some((*is_ref, *is_mut)),
            FnParam::Typed {
                pat:
                    Pat {
                        kind: PatKind::Ident { name, .. },
                        ..
                    },
                ..
            } if name == "self" => Some((false, false)),
            _ => None,
        });
        if self_recv.is_some() && self_param_info.is_none() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("`{}` is an associated function, not a method", decl.name),
            ));
        }

        let mut param_tes: Vec<TypeExpr> = Vec::with_capacity(decl.params.len());
        for (pi, p) in decl.params.iter().enumerate() {
            match p {
                FnParam::SelfParam {
                    is_ref,
                    is_mut,
                    span: psp,
                } => {
                    if self_recv.is_none() {
                        let self_te = TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: vec![String::from("Self")],
                                args: Vec::new(),
                            },
                            span: *psp,
                        };
                        let te = if *is_ref {
                            TypeExpr {
                                kind: TypeExprKind::Ref {
                                    mutable: *is_mut,
                                    inner: Box::new(self_te),
                                },
                                span: *psp,
                            }
                        } else {
                            self_te
                        };
                        param_tes.push(te);
                    }
                }
                FnParam::Typed { pat, ty, .. } => {
                    if pi == 0
                        && self_recv.is_some()
                        && matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                    {
                        continue;
                    }
                    param_tes.push(ty.clone());
                }
            }
        }
        if args.len() != param_tes.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "{} `{}` expects {} argument(s), found {}",
                    if self_recv.is_some() {
                        "method"
                    } else {
                        "function"
                    },
                    decl.name,
                    param_tes.len(),
                    args.len()
                ),
            ));
        }

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        self.bind_explicit_generic_args(
            &decl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl_mod,
            span,
        )?;
        // Infer `B` in `iter.collect::<Vec<_>>()` / `iter.partition::<Vec<_>, _>(...)` and
        // `T` in `iter.cloned()` / `iter.copied()` from `<Self as Iterator>::Item`.
        if let Some(st) = self_ty
            && ((args.is_empty() && matches!(decl.name.as_str(), "collect" | "cloned" | "copied"))
                || (args.len() == 1 && decl.name == "partition"))
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self.sema.resolve_assoc_type(st, Some(iter_tid), "Item")
        {
            if matches!(decl.name.as_str(), "collect" | "partition")
                && let Some(GenericParam::Type {
                    name: collect_gp, ..
                }) = decl.generics.first()
                && !inf_types.contains_key(collect_gp)
            {
                if let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path { segs, args: pargs },
                    ..
                })) = explicit_ty_args.first()
                    && (pargs.len() == 1 || pargs.len() == 2)
                    && pargs
                        .iter()
                        .any(|a| matches!(a, GenericArg::Type(te) if type_expr_has_infer(te)))
                    && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                {
                    let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                    let is_res_or_opt = Some(unwrapped_gid) == self.sema.core_result_gid()
                        || Some(unwrapped_gid) == self.sema.core_option_gid();
                    if !(is_res_or_opt && expected.is_some()) {
                        let mut margs: Option<Vec<MonoArg>> = None;
                        if pargs.len() == 1 {
                            let inner_arg = if let Some(GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Slice(inner),
                                ..
                            })) = pargs.first()
                                && matches!(inner.kind, TypeExprKind::Infer)
                            {
                                self.sema.types.intern_slice(item_ty)
                            } else if is_res_or_opt
                                && let Some((igid, imargs)) =
                                    self.sema.mono_type_origin.get(&item_ty).cloned()
                                && igid == unwrapped_gid
                                && let Some(MonoArg::Type(ok_t)) = imargs.first()
                                && let Some(vgid) = self.sema.core_vec_gid()
                                && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(*ok_t)],
                                    span,
                                )
                            {
                                vt
                            } else {
                                item_ty
                            };
                            margs = Some(vec![MonoArg::Type(inner_arg)]);
                        } else if pargs.len() == 2
                            && is_res_or_opt
                            && let Some((igid, imargs)) =
                                self.sema.mono_type_origin.get(&item_ty).cloned()
                            && igid == unwrapped_gid
                            && imargs.len() == 2
                            && let (MonoArg::Type(ok_t), MonoArg::Type(err_t)) =
                                (&imargs[0], &imargs[1])
                        {
                            let ok_arg = match &pargs[0] {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }) => Some(*ok_t),
                                GenericArg::Type(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: csegs,
                                            args: cargs,
                                        },
                                    ..
                                }) if cargs.len() == 1
                                    && matches!(
                                        &cargs[0],
                                        GenericArg::Type(te) if type_expr_has_infer(te)
                                    )
                                    && let Some(cgid) =
                                        self.sema.resolve_generic_type_path(csegs, self.mod_id) =>
                                {
                                    let elem_arg = if let GenericArg::Type(TypeExpr {
                                        kind: TypeExprKind::Slice(si),
                                        ..
                                    }) = &cargs[0]
                                        && matches!(si.kind, TypeExprKind::Infer)
                                    {
                                        self.sema.types.intern_slice(*ok_t)
                                    } else {
                                        *ok_t
                                    };
                                    self.sema
                                        .instantiate_generic_type_mono(
                                            cgid,
                                            vec![MonoArg::Type(elem_arg)],
                                            span,
                                        )
                                        .ok()
                                }
                                GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                }
                                _ => None,
                            };
                            let err_arg = match &pargs[1] {
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                }) => Some(*err_t),
                                GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                }
                                _ => None,
                            };
                            if let (Some(oa), Some(ea)) = (ok_arg, err_arg) {
                                margs = Some(vec![MonoArg::Type(oa), MonoArg::Type(ea)]);
                            }
                        } else if pargs.len() == 2
                            && let TypeKind::Tuple(tt) = self.sema.types.get(item_ty).clone()
                            && tt.elems.len() == 2
                        {
                            let mut pair = Vec::with_capacity(2);
                            let mut ok = true;
                            for (pa, &et) in pargs.iter().zip(tt.elems.iter()) {
                                match pa {
                                    GenericArg::Type(te) if type_expr_has_infer(te) => {
                                        pair.push(MonoArg::Type(et));
                                    }
                                    GenericArg::Type(te) => {
                                        if let Ok(rt) =
                                            self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                        {
                                            pair.push(MonoArg::Type(rt));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    _ => {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                            if ok {
                                margs = Some(pair);
                            }
                        }
                        if let Some(mut margs) = margs {
                            let g_params = self.sema.generic_types[unwrapped_gid.0 as usize]
                                .generics
                                .clone();
                            let g_mod = self.sema.generic_types[unwrapped_gid.0 as usize].mod_id;
                            for gp in g_params.iter().skip(margs.len()) {
                                if let GenericParam::Type {
                                    default: Some(d), ..
                                } = gp
                                    && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                                {
                                    margs.push(MonoArg::Type(dt));
                                }
                            }
                            if let Ok(cty) =
                                self.sema.instantiate_generic_type_mono(gid, margs, span)
                            {
                                inf_types.insert(collect_gp.clone(), cty);
                            }
                        }
                    }
                }
            } else if matches!(decl.name.as_str(), "cloned" | "copied")
                && !inf_types.contains_key("T")
                && let Some(inner) = self.sema.types.deref_inner(item_ty)
            {
                inf_types.insert(String::from("T"), inner);
            }
        }
        // Resolve partial tuple turbofish arguments on Iterator methods such as
        // `tuple_windows::<(_, _)>()` by filling `_` slots with `<Self as Iterator>::Item`.
        if let Some(st) = self_ty
            && !explicit_ty_args.is_empty()
            && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
            && let Some(item_ty) = self.sema.resolve_assoc_type(st, Some(iter_tid), "Item")
        {
            for (gp, arg) in decl.generics.iter().zip(explicit_ty_args.iter()) {
                let GenericParam::Type { name, .. } = gp else {
                    continue;
                };
                if inf_types.contains_key(name) {
                    continue;
                }
                if let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Tuple(elems),
                    ..
                }) = arg
                    && !elems.is_empty()
                    && elems.iter().any(|e| matches!(e.kind, TypeExprKind::Infer))
                {
                    let mut resolved_elems = Vec::with_capacity(elems.len());
                    let mut ok = true;
                    for e in elems {
                        if matches!(e.kind, TypeExprKind::Infer) {
                            resolved_elems.push(item_ty);
                        } else if let Ok(et) = self.sema.resolve_type(e, self.mod_id, self.self_ty)
                        {
                            resolved_elems.push(et);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        let tup_ty = self.sema.types.intern_tuple(resolved_elems);
                        inf_types.insert(name.clone(), tup_ty);
                    }
                }
            }
        }
        if let Some(exp_ty) = expected
            && let Some(ret_te) = &decl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            self.sema.unify_type_expr(
                ret_te,
                exp_ty,
                &decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl_mod,
                self_ty,
            );
        }
        if let Some(TypeExpr {
            kind: TypeExprKind::ImplFn(fb),
            ..
        }) = &decl.ret
            && let Some((ref exp_params, exp_ret)) = self.expected_closure_sig
        {
            for (fbp, &ep) in fb.params.iter().zip(exp_params.iter()) {
                self.sema.unify_type_expr(
                    fbp,
                    ep,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
            if let (Some(fbr), Some(er)) = (fb.ret.as_deref(), exp_ret) {
                self.sema.unify_type_expr(
                    fbr,
                    er,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
            }
        }

        // Method-level generic parameters shadow impl-level generic parameters with the same name.
        let shadowed_impl_subst = impl_subst.map(|isub| {
            let mut filtered = isub.clone();
            for gp in &decl.generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        filtered.types.remove(name);
                    }
                    GenericParam::Const { name, .. } => {
                        filtered.consts.remove(name);
                    }
                }
            }
            filtered
        });
        let eff_impl_subst = shadowed_impl_subst.as_ref();
        if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
            self.propagate_where_bounds(
                &decl.where_assoc_bounds,
                &decl.where_trait_bounds,
                &decl.generics,
                tpl_mod,
                self_ty,
                eff_impl_subst,
                &mut inf_types,
                &mut inf_consts,
            );
        }

        let mut checked_args: Vec<Option<HirExpr>> = vec![None; args.len()];

        let mut defer_to_b = vec![false; args.len()];
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if expr_is_closure_like(a) {
                defer_to_b[i] = true;
            } else {
                let unwrapped = match &pte.kind {
                    TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                    _ => pte,
                };
                let is_fn_bound_param = if let TypeExprKind::Path { segs, args: pargs } =
                    &unwrapped.kind
                    && segs.len() == 1
                    && pargs.is_empty()
                {
                    decl.generics.iter().any(|g| {
                        matches!(
                            g,
                            GenericParam::Type {
                                name,
                                fn_bound: Some(_),
                                ..
                            } if name == &segs[0]
                        )
                    })
                } else {
                    false
                };
                if is_fn_bound_param
                    && (self.expr_has_unbound_generic_ret(a)
                        || matches!(
                            &a.kind,
                            ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } if parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && ((segs.len() >= 2
                                    && self
                                        .sema
                                        .resolve_generic_type_path(
                                            &segs[..segs.len() - 1],
                                            self.mod_id,
                                        )
                                        .is_some())
                                    || self
                                        .sema
                                        .resolve_generic_fn_path(segs, self.mod_id)
                                        .is_some())
                        ))
                {
                    defer_to_b[i] = true;
                }
            }
        }
        let is_empty_arr = |ex: &Expr| -> bool {
            let inner = match &ex.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => expr.as_ref(),
                _ => ex,
            };
            let base = match &inner.kind {
                ExprKind::Index { base, index } if matches!(index.kind, ExprKind::Range { .. }) => {
                    base.as_ref()
                }
                _ => inner,
            };
            matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
        };
        // If any non-closure callable argument (e.g. `Vec::as_slice` in
        // `opt.map_or(&[][..], Vec::as_slice)`) is deferred to Pass B, also defer
        // bare `None` and empty array/slice literals whose type parameter may be
        // unified by that callable's return type.
        if defer_to_b
            .iter()
            .enumerate()
            .any(|(j, &d)| d && !matches!(args[j].kind, ExprKind::Closure { .. }))
        {
            for (i, a) in args.iter().enumerate() {
                if !defer_to_b[i] && (is_bare_none_path(a) || is_empty_arr(a)) {
                    defer_to_b[i] = true;
                }
            }
        }

        // Pass A1: non-closure, non-deferred arguments.
        // Pass A2: untyped number literals and un-turbofished `.cast()` calls (now informed by A1 bindings).
        let is_deferred_a = |e: &Expr| -> bool {
            is_untyped_num_lit(e)
                || is_untyped_int_expr(e)
                || is_bare_none_path(e)
                || expr_has_untyped_num_lit(e)
                || is_empty_arr(e)
                || matches!(
                    &e.kind,
                    ExprKind::MethodCall { method, ty_args, args, .. }
                        if method == "cast" && ty_args.is_empty() && args.is_empty()
                )
        };
        let pending_arg0 = self.pending_arg0_hint.take();
        for pass_untyped in [false, true] {
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if defer_to_b[i] {
                    continue;
                }
                if is_deferred_a(a) != pass_untyped {
                    continue;
                }
                // Propagate trait-bound type arguments from already-bound generics
                // (e.g. `V = u32x4` with `V: MultiLane<A>` -> `A = [u32; 4]`) before checking `a`.
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                let mut hint = self
                    .try_resolve_under(
                        pte,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                    .or(
                        if i == 0
                            && let Some(super::PendingArgHint::Type(t)) = pending_arg0
                        {
                            Some(t)
                        } else {
                            None
                        },
                    )
                    .or_else(|| {
                        self.infer_untyped_int_from_trait_bound(
                            a,
                            pte,
                            &decl.generics,
                            &decl.where_trait_bounds,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        self.infer_empty_vec_from_into_iter_bound(
                            a,
                            pte,
                            &decl.generics,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        self.infer_range_from_range_bounds_bound(
                            a,
                            pte,
                            &decl.generics,
                            tpl_mod,
                            self_ty,
                            eff_impl_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        let ctor_gid = self.extract_unannotated_ctor_gid(a)?;
                        let TypeExprKind::Path { segs, args: pargs } = &pte.kind else {
                            return None;
                        };
                        if segs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let GenericParam::Type {
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = decl.generics.iter().find(
                            |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                        )?
                        else {
                            return None;
                        };
                        for tb in trait_bounds
                            .iter()
                            .chain(trait_bound_args.iter().map(|(p, _)| p))
                        {
                            if let Some(btid) = self.sema.resolve_trait_path(tb, tpl_mod)
                                && let Some(spec_ty) = self
                                    .find_unique_concrete_trait_target_for_method(
                                        ctor_gid,
                                        "",
                                        Some(btid),
                                    )
                            {
                                return Some(spec_ty);
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        // Infer `PhantomData<U>` when `a` is bare `PhantomData`, `pte` is an
                        // unbound generic param `T`, and `decl.ret` mentions `T::Assoc` matched
                        // against `expected` (e.g. `self.next_element_seed(PhantomData)`).
                        let ExprKind::Path {
                            segs: asegs,
                            parent_ty_args: apargs,
                            ty_args: atargs,
                        } = &a.kind
                        else {
                            return None;
                        };
                        if !apargs.is_empty() || !atargs.is_empty() {
                            return None;
                        }
                        let pgid = self.sema.resolve_generic_type_path(asegs, self.mod_id)?;
                        if self.sema.generic_types[pgid.0 as usize].name != "PhantomData" {
                            return None;
                        }
                        let TypeExprKind::Path {
                            segs: psegs,
                            args: pargs,
                        } = &pte.kind
                        else {
                            return None;
                        };
                        if psegs.len() != 1 || !pargs.is_empty() {
                            return None;
                        }
                        let tname = &psegs[0];
                        let exp_ty = expected?;
                        let ret_te = decl.ret.as_ref()?;
                        // Replace any `T::Assoc` path in `ret_te` with a synthetic generic param
                        // `__pd_inner` and unify against `exp_ty`.
                        fn replace_t_assoc(te: &TypeExpr, tname: &str) -> (TypeExpr, bool) {
                            let sp = te.span;
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    if segs.len() == 2 && segs[0] == tname && args.is_empty() {
                                        return (
                                            TypeExpr {
                                                kind: TypeExprKind::Path {
                                                    segs: vec![String::from("__pd_inner")],
                                                    args: Vec::new(),
                                                },
                                                span: sp,
                                            },
                                            true,
                                        );
                                    }
                                    let mut hit = false;
                                    let nargs = args
                                        .iter()
                                        .map(|ga| match ga {
                                            GenericArg::Type(t) => {
                                                let (nt, h) = replace_t_assoc(t, tname);
                                                hit |= h;
                                                GenericArg::Type(nt)
                                            }
                                            GenericArg::Const(c) => GenericArg::Const(c.clone()),
                                        })
                                        .collect();
                                    (
                                        TypeExpr {
                                            kind: TypeExprKind::Path {
                                                segs: segs.clone(),
                                                args: nargs,
                                            },
                                            span: sp,
                                        },
                                        hit,
                                    )
                                }
                                TypeExprKind::Tuple(es) => {
                                    let mut hit = false;
                                    let nes = es
                                        .iter()
                                        .map(|e| {
                                            let (ne, h) = replace_t_assoc(e, tname);
                                            hit |= h;
                                            ne
                                        })
                                        .collect();
                                    (
                                        TypeExpr {
                                            kind: TypeExprKind::Tuple(nes),
                                            span: sp,
                                        },
                                        hit,
                                    )
                                }
                                _ => (te.clone(), false),
                            }
                        }
                        let (patched_ret, hit) = replace_t_assoc(ret_te, tname);
                        if !hit {
                            return None;
                        }
                        let mut synth_gens = decl.generics.clone();
                        synth_gens.push(GenericParam::Type {
                            name: String::from("__pd_inner"),
                            fn_bound: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            default: None,
                            span,
                        });
                        let mut tmp_types = inf_types.clone();
                        let mut tmp_consts = inf_consts.clone();
                        self.sema.unify_type_expr(
                            &patched_ret,
                            exp_ty,
                            &synth_gens,
                            &mut tmp_types,
                            &mut tmp_consts,
                            tpl_mod,
                            self_ty,
                        );
                        let inner_ty = tmp_types.get("__pd_inner").copied()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                pgid,
                                vec![MonoArg::Type(inner_ty)],
                                a.span,
                            )
                            .ok()
                    });
                // If an arg like `None` or untyped int `0` has no hint yet (e.g.
                // `iter.fold(None, |_, x| Some(x))` or `opt.map_or(0, |p| p.minimum_len())`),
                // peek at any sibling closure argument's return expression to infer `pte`.
                let is_none_arg = matches!(
                    &a.kind,
                    ExprKind::Path { segs, .. }
                        if segs.last().map(String::as_str) == Some("None")
                );
                let is_untyped_int_arg = is_untyped_int_expr(a);
                let is_empty_arr_arg = {
                    let inner = match &a.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                            expr,
                        } => expr.as_ref(),
                        _ => a,
                    };
                    let base = match &inner.kind {
                        ExprKind::Index { base, index }
                            if matches!(index.kind, ExprKind::Range { .. }) =>
                        {
                            base.as_ref()
                        }
                        _ => inner,
                    };
                    matches!(&base.kind, ExprKind::Array(es) if es.is_empty())
                };
                if hint.is_none() && (is_none_arg || is_untyped_int_arg || is_empty_arr_arg) {
                    for (ca, cpte) in args.iter().zip(param_tes.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &ca.kind
                        else {
                            continue;
                        };
                        let unwrapped = match &cpte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => cpte,
                        };
                        let TypeExprKind::Path {
                            segs: cpsegs,
                            args: cpargs,
                        } = &unwrapped.kind
                        else {
                            continue;
                        };
                        if cpsegs.len() != 1 || !cpargs.is_empty() {
                            continue;
                        }
                        let Some(fb) = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &cpsegs[0] => Some(fb),
                            _ => None,
                        }) else {
                            continue;
                        };
                        let Some(ret_te) = fb.ret.as_ref() else {
                            continue;
                        };
                        let mark = self.hint_env.len();
                        for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                            if let Some(pt) = self.try_resolve_under(
                                fbp,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ) {
                                self.push_pat_hint_bindings(&cp.pat, pt, "");
                            }
                        }
                        let inferred_ret = self.quick_infer_expr_ty(cbody);
                        self.hint_env.truncate(mark);
                        if let Some(ir) = inferred_ret {
                            if is_untyped_int_arg && !self.sema.types.is_int(ir) {
                                continue;
                            }
                            self.sema.unify_type_expr(
                                ret_te,
                                ir,
                                &decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl_mod,
                                self_ty,
                            );
                            hint = self.try_resolve_under(
                                pte,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            );
                            if hint.is_some() {
                                break;
                            }
                        }
                    }
                }
                // If an arg is an untyped int or tuple containing elements needing inference
                // (e.g. `guard((0, &mut *self), |(idx, s)| ...)` or
                // `iter.fold((Vec::new(), false), |(mut args, drop_next), arg| ...)`),
                // scan any sibling closure param whose type references `pte`.
                if hint.is_none()
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && (is_untyped_int_expr(a)
                        || matches!(
                            &a.kind,
                            ExprKind::Tuple(es)
                                if es.iter().any(|e| {
                                    is_untyped_int_expr(e)
                                        || super::ast_util::expr_needs_inference_hint(e)
                                })
                        ))
                {
                    let param_gname = &psegs[0];
                    for (ca, cpte) in args.iter().zip(param_tes.iter()) {
                        let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &ca.kind
                        else {
                            continue;
                        };
                        let unwrapped = match &cpte.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => cpte,
                        };
                        let TypeExprKind::Path {
                            segs: cpsegs,
                            args: cpargs,
                        } = &unwrapped.kind
                        else {
                            continue;
                        };
                        if cpsegs.len() != 1 || !cpargs.is_empty() {
                            continue;
                        }
                        let Some(fb) = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &cpsegs[0] => Some(fb),
                            _ => None,
                        }) else {
                            continue;
                        };
                        if fb.params.len() != cparams.len() {
                            continue;
                        }
                        let Some((match_idx, fp_is_ref, fp_is_mut)) =
                            fb.params.iter().enumerate().find_map(|(k, fbp)| {
                                let (is_r, is_m, inner) = match &fbp.kind {
                                    TypeExprKind::Ref { mutable, inner } => {
                                        (true, *mutable, inner.as_ref())
                                    }
                                    _ => (false, false, fbp),
                                };
                                let ok = matches!(
                                    &inner.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1
                                            && args.is_empty()
                                            && &segs[0] == param_gname
                                );
                                ok.then_some((k, is_r, is_m))
                            })
                        else {
                            continue;
                        };
                        let mark = self.hint_env.len();
                        for (k, (cp, fbp)) in cparams.iter().zip(fb.params.iter()).enumerate() {
                            if k == match_idx {
                                continue;
                            }
                            if let Some(pt) = self.try_resolve_under(
                                fbp,
                                tpl_mod,
                                self_ty,
                                eff_impl_subst,
                                &inf_types,
                                &inf_consts,
                            ) {
                                self.push_pat_hint_bindings(&cp.pat, pt, "");
                            }
                        }
                        if is_untyped_int_expr(a) {
                            if let PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            } = &cparams[match_idx].pat.kind
                                && let Some(raw) = self.scan_expr_for_var_hint(pname, cbody)
                            {
                                let unwrapped_ty = if fp_is_ref {
                                    self.sema.types.deref_inner(raw).unwrap_or(raw)
                                } else {
                                    raw
                                };
                                if self.sema.types.is_int(unwrapped_ty) {
                                    hint = Some(unwrapped_ty);
                                }
                            }
                        } else if let (ExprKind::Tuple(es), PatKind::Tuple { elems: cpats, .. }) =
                            (&a.kind, &cparams[match_idx].pat.kind)
                            && es.len() == cpats.len()
                        {
                            for (e, p) in es.iter().zip(cpats.iter()) {
                                if !is_untyped_int_expr(e)
                                    && !super::ast_util::expr_needs_inference_hint(e)
                                    && let Some(et) = self.quick_infer_expr_ty(e)
                                {
                                    let bty = if fp_is_ref {
                                        self.sema.types.intern_ref(fp_is_mut, et)
                                    } else {
                                        et
                                    };
                                    self.push_pat_hint_bindings(p, bty, "");
                                }
                            }
                            let mut tup_tys = Vec::with_capacity(es.len());
                            let mut any_inferred = false;
                            let mut all_ok = true;
                            for (e, p) in es.iter().zip(cpats.iter()) {
                                if is_untyped_int_expr(e)
                                    || super::ast_util::expr_needs_inference_hint(e)
                                {
                                    let inferred = if let PatKind::Ident {
                                        name: pname,
                                        subpat: None,
                                        ..
                                    } = &p.kind
                                    {
                                        self.infer_collection_ctor_hint(
                                            pname,
                                            e,
                                            &[],
                                            Some(cbody),
                                            None,
                                            false,
                                        )
                                        .or_else(|| {
                                            self.scan_expr_for_var_hint(pname, cbody).and_then(
                                                |raw| {
                                                    let u = if fp_is_ref {
                                                        self.sema
                                                            .types
                                                            .deref_inner(raw)
                                                            .unwrap_or(raw)
                                                    } else {
                                                        raw
                                                    };
                                                    if is_untyped_int_expr(e) {
                                                        self.sema.types.is_int(u).then_some(u)
                                                    } else {
                                                        Some(u)
                                                    }
                                                },
                                            )
                                        })
                                    } else {
                                        None
                                    };
                                    if let Some(it) = inferred {
                                        tup_tys.push(it);
                                        any_inferred = true;
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                } else if let Some(et) = self.quick_infer_expr_ty(e) {
                                    tup_tys.push(et);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok && any_inferred {
                                hint = Some(self.sema.types.intern_tuple(tup_tys));
                            }
                        } else if let (
                            ExprKind::Tuple(es),
                            PatKind::Ident {
                                name: pname,
                                subpat: None,
                                ..
                            },
                        ) = (&a.kind, &cparams[match_idx].pat.kind)
                            && !es.is_empty()
                            && es.iter().any(is_untyped_int_expr)
                        {
                            let mut tup_tys = Vec::with_capacity(es.len());
                            let mut any_inferred = false;
                            let mut all_ok = true;
                            for (j, e) in es.iter().enumerate() {
                                if is_untyped_int_expr(e) {
                                    if let Some(ft) = self
                                        .scan_expr_for_tuple_field_hint(pname, j as u32, cbody)
                                        .filter(|&t| self.sema.types.is_int(t))
                                    {
                                        tup_tys.push(ft);
                                        any_inferred = true;
                                    } else {
                                        all_ok = false;
                                        break;
                                    }
                                } else if let Some(et) = self.quick_infer_expr_ty(e) {
                                    tup_tys.push(et);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok && any_inferred {
                                hint = Some(self.sema.types.intern_tuple(tup_tys));
                            }
                        }
                        self.hint_env.truncate(mark);
                        if hint.is_some() {
                            break;
                        }
                    }
                }
                let arg_csig = self.closure_hint_for_param(
                    pte,
                    &decl.generics,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                    decl.ret.as_ref().zip(expected),
                );
                let saved_csig = self.expected_closure_sig.take();
                let merged_csig = match (arg_csig, &saved_csig) {
                    (Some((cp, None)), Some((sp, Some(sret)))) if sp.is_empty() || cp == *sp => {
                        Some((cp, Some(*sret)))
                    }
                    (c, _) => c,
                };
                self.expected_closure_sig = merged_csig;
                // For `K: Borrow<Q>` or `Q: Equivalent<K>` lookup params `key: &Q`,
                // hint untyped key expressions with `&K` and peel redundant `&&K` refs.
                let borrow_key_ty: Option<TypeId> = if let TypeExprKind::Ref {
                    mutable: false,
                    inner: q_te,
                } = &pte.kind
                    && let TypeExprKind::Path {
                        segs: q_segs,
                        args: q_args,
                    } = &q_te.kind
                    && q_segs.len() == 1
                    && q_args.is_empty()
                {
                    let q_name = &q_segs[0];
                    let from_where = decl.where_trait_bounds.iter().find_map(
                        |(lhs_te, tpath, targs)| {
                            let tlast = tpath.last().map(String::as_str)?;
                            if tlast == "Borrow"
                                && let Some(GenericArg::Type(b_te)) = targs.first()
                                && matches!(
                                    &b_te.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == q_name
                                )
                            {
                                self.try_resolve_under(
                                    lhs_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            } else if tlast == "Equivalent"
                                && matches!(
                                    &lhs_te.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() && &segs[0] == q_name
                                )
                                && let Some(GenericArg::Type(k_te)) = targs.first()
                            {
                                self.try_resolve_under(
                                    k_te,
                                    tpl_mod,
                                    self_ty,
                                    eff_impl_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            } else {
                                None
                            }
                        },
                    );
                    from_where.or_else(|| {
                        decl.generics.iter().find_map(|gp| {
                            let GenericParam::Type {
                                name,
                                trait_bound_args,
                                ..
                            } = gp
                            else {
                                return None;
                            };
                            if name != q_name {
                                return None;
                            }
                            trait_bound_args.iter().find_map(|(tpath, targs)| {
                                if tpath.last().map(String::as_str) == Some("Equivalent")
                                    && let Some(GenericArg::Type(k_te)) = targs.first()
                                {
                                    self.try_resolve_under(
                                        k_te,
                                        tpl_mod,
                                        self_ty,
                                        eff_impl_subst,
                                        &inf_types,
                                        &inf_consts,
                                    )
                                } else {
                                    None
                                }
                            })
                        })
                    })
                } else {
                    None
                };
                if hint.is_none()
                    && let Some(kt) = borrow_key_ty
                    && super::ast_util::expr_needs_inference_hint(a)
                {
                    hint = Some(self.sema.types.intern_ref(false, kt));
                }
                let ha_res = if i == 0
                    && hint.is_none()
                    && let Some(super::PendingArgHint::IterItem(item_ty)) = pending_arg0
                {
                    self.check_iter_expr_with_item_hint(a, item_ty)
                } else {
                    self.check_generic_arg_expr(
                        a,
                        pte,
                        hint,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &inf_types,
                        &inf_consts,
                    )
                };
                self.expected_closure_sig = saved_csig;
                let mut ha = ha_res?;
                if let Some(kt) = borrow_key_ty {
                    let want_ref = self.sema.types.intern_ref(false, kt);
                    while ha.ty != want_ref
                        && let TypeKind::Ref { inner, .. } = self.sema.types.get(ha.ty).clone()
                        && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
                    {
                        ha = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ha),
                            },
                            ty: inner,
                            span: a.span,
                        };
                    }
                }
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                self.unify_fn_bound_ret(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
                    self.propagate_where_bounds(
                        &decl.where_assoc_bounds,
                        &decl.where_trait_bounds,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &mut inf_types,
                        &mut inf_consts,
                    );
                }
                checked_args[i] = Some(ha);
            }
        }

        // Pass B: closure, generic fn path, and bare `None` arguments (in that order, so
        // closures/fn-paths unify return type parameters before `None` is checked).
        for phase in 0u8..3u8 {
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if !defer_to_b[i] {
                    continue;
                }
                let arg_phase = if expr_is_closure_like(a) {
                    0u8
                } else if is_bare_none_path(a) || is_empty_arr(a) {
                    2u8
                } else {
                    1u8
                };
                if arg_phase != phase {
                    continue;
                }
                if let ExprKind::Closure {
                    ret: Some(cret), ..
                } = &a.kind
                {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    if let TypeExprKind::Path { segs, args: pargs } = &unwrapped.kind
                        && segs.len() == 1
                        && pargs.is_empty()
                        && let Some(fb_ret) = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => fb.ret.as_deref(),
                            _ => None,
                        })
                    {
                        self.unify_partial_type_exprs(
                            fb_ret,
                            tpl_mod,
                            cret,
                            self.mod_id,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            self_ty,
                        );
                    }
                }
                let exp_hint = self.try_resolve_under(
                    pte,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                );
                let csig = self.closure_hint_for_param(
                    pte,
                    &decl.generics,
                    tpl_mod,
                    self_ty,
                    eff_impl_subst,
                    &inf_types,
                    &inf_consts,
                    decl.ret.as_ref().zip(expected),
                );
                let partial_ret = if csig.as_ref().is_some_and(|(_, r)| r.is_none()) {
                    let unwrapped = match &pte.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => pte,
                    };
                    if let TypeExprKind::Path { segs, args: pargs } = &unwrapped.kind
                        && segs.len() == 1
                        && pargs.is_empty()
                    {
                        let mut pr_sub = eff_impl_subst.cloned().unwrap_or_default();
                        for (k, &v) in &inf_types {
                            pr_sub.types.insert(k.clone(), v);
                        }
                        for (k, &v) in &inf_consts {
                            pr_sub.consts.insert(k.clone(), v);
                        }
                        let pr_sub_opt = if pr_sub.types.is_empty() && pr_sub.consts.is_empty() {
                            None
                        } else {
                            Some(pr_sub)
                        };
                        let direct = decl.generics.iter().find_map(|g| match g {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => fb.ret.as_deref().map(|r| {
                                if let Some(ref ep) = self.expected_partial_ty
                                    && let TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                    } = &r.kind
                                    && rsegs.len() == 1
                                    && rargs.is_empty()
                                    && let Some(decl_ret) = decl.ret.as_ref()
                                    && let TypeExprKind::Path {
                                        segs: dsegs,
                                        args: dargs,
                                    } = &decl_ret.kind
                                    && dsegs == rsegs
                                    && dargs.is_empty()
                                {
                                    ep.clone()
                                } else {
                                    (tpl_mod, r.clone(), pr_sub_opt.clone())
                                }
                            }),
                            _ => None,
                        });
                        direct.or_else(|| {
                            let tbounds: Vec<Vec<String>> = decl
                                .generics
                                .iter()
                                .find_map(|g| match g {
                                    GenericParam::Type {
                                        name, trait_bounds, ..
                                    } if name == &segs[0] => Some(trait_bounds.clone()),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            for tb in &tbounds {
                                let Some(req_tid) = self.sema.resolve_trait_path(tb, tpl_mod)
                                else {
                                    continue;
                                };
                                for ti in &self.sema.trait_impls {
                                    if ti.trait_id != Some(req_tid) {
                                        continue;
                                    }
                                    let imp_mod = ti.mod_id;
                                    let imp_target = &ti.block.target;
                                    let TypeExprKind::Path {
                                        segs: tsegs,
                                        args: targs,
                                    } = &imp_target.kind
                                    else {
                                        continue;
                                    };
                                    if tsegs.len() != 1 || !targs.is_empty() {
                                        continue;
                                    }
                                    let bname = &tsegs[0];
                                    if let Some(r) =
                                        ti.block.generics.iter().find_map(|g| match g {
                                            GenericParam::Type {
                                                name,
                                                fn_bound: Some(fb),
                                                ..
                                            } if name == bname => fb.ret.as_deref().cloned(),
                                            _ => None,
                                        })
                                    {
                                        return Some((imp_mod, r, pr_sub_opt.clone()));
                                    }
                                }
                            }
                            None
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                let saved = self.expected_closure_sig.take();
                let saved_pr = self.expected_closure_partial_ret.take();
                let saved_ep = self.expected_partial_ty.take();
                let merged_csig = match (csig, &saved) {
                    (Some((cp, None)), Some((sp, Some(sret)))) if sp.is_empty() || cp == *sp => {
                        Some((cp, Some(*sret)))
                    }
                    (c, _) => c,
                };
                self.expected_closure_sig = merged_csig;
                self.expected_closure_partial_ret = partial_ret;
                let ha_res = self.check_expr(a, exp_hint);
                self.expected_closure_sig = saved;
                self.expected_closure_partial_ret = saved_pr;
                self.expected_partial_ty = saved_ep;
                let ha = ha_res?;
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                self.unify_fn_bound_ret(
                    pte,
                    ha.ty,
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                    self_ty,
                );
                self.propagate_trait_bound_args(
                    &decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl_mod,
                );
                if !decl.where_assoc_bounds.is_empty() || !decl.where_trait_bounds.is_empty() {
                    self.propagate_where_bounds(
                        &decl.where_assoc_bounds,
                        &decl.where_trait_bounds,
                        &decl.generics,
                        tpl_mod,
                        self_ty,
                        eff_impl_subst,
                        &mut inf_types,
                        &mut inf_consts,
                    );
                }
                checked_args[i] = Some(ha);
            }
        }

        // If `expected` was `None` inside an unannotated closure or RPIT function with a
        // partial return type (e.g. `Result<(), F>` from `Result::or_else`), unify any
        // concrete generic arguments of `partial_rpit_ret` against `decl.ret`.
        if expected.is_none()
            && let Some((pr_mod, pr_te, pr_sub)) = self.partial_rpit_ret.clone()
            && let Some(ret_te) = &decl.ret
            && let TypeExprKind::Path {
                segs: pr_segs,
                args: pr_args,
            } = &pr_te.kind
            && let Some(pr_last) = pr_segs.last().map(String::as_str)
        {
            let resolve_pr_arg = |this: &mut Self, te: &TypeExpr| -> Option<TypeId> {
                if let Some(ref s) = pr_sub {
                    this.sema.push_subst(s.clone());
                    let r = this.sema.resolve_type(te, pr_mod, this.self_ty).ok();
                    this.sema.pop_subst();
                    r
                } else {
                    this.sema.resolve_type(te, pr_mod, this.self_ty).ok()
                }
            };
            // Resolve type aliases like `type Emit<T = ()> = Result<T, EmitError>` on `decl.ret`.
            let ret_expanded: Option<(Vec<String>, Vec<GenericArg>)> = match &ret_te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.last().map(String::as_str) == Some(pr_last) {
                        Some((segs.clone(), args.clone()))
                    } else if let Some(gid) = self.sema.resolve_generic_type_path(segs, tpl_mod)
                        && let GenericTypeKind::Alias(aliased) =
                            self.sema.generic_types[gid.0 as usize].kind.clone()
                        && let TypeExprKind::Path {
                            segs: aseg,
                            args: aargs,
                        } = &aliased.kind
                        && aseg.last().map(String::as_str) == Some(pr_last)
                    {
                        let gparams = self.sema.generic_types[gid.0 as usize].generics.clone();
                        let mut mapped = Vec::with_capacity(aargs.len());
                        for aa in aargs {
                            if let GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs: ps, args: pa },
                                ..
                            }) = aa
                                && ps.len() == 1
                                && pa.is_empty()
                                && let Some(gidx) = gparams.iter().position(|gp| {
                                    matches!(gp, GenericParam::Type { name, .. } if name == &ps[0])
                                })
                                && let Some(sub_arg) = args.get(gidx)
                            {
                                mapped.push(sub_arg.clone());
                            } else {
                                mapped.push(aa.clone());
                            }
                        }
                        Some((aseg.clone(), mapped))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some((_, rargs)) = ret_expanded
                && rargs.len() == pr_args.len()
            {
                for (ra, pa) in rargs.iter().zip(pr_args.iter()) {
                    if let (GenericArg::Type(rte), GenericArg::Type(pte)) = (ra, pa)
                        && !super::type_expr_has_infer(pte)
                        && let Some(concrete_ty) = resolve_pr_arg(self, pte)
                    {
                        self.sema.unify_type_expr(
                            rte,
                            concrete_ty,
                            &decl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                    }
                }
            }
        }

        let (fn_subst, fn_mono_args) = self.finalize_generic_bindings(
            &decl.name,
            &decl.generics,
            &inf_types,
            &inf_consts,
            tpl_mod,
            span,
        )?;

        let mut mono_args = Vec::with_capacity(impl_generics.len() + fn_mono_args.len());
        let mut full_subst = SubstEnv::default();
        if let Some(isub) = impl_subst {
            full_subst = isub.clone();
            for gp in impl_generics {
                match gp {
                    GenericParam::Type { name, .. } => {
                        if let Some(&tid) = isub.types.get(name) {
                            mono_args.push(MonoArg::Type(tid));
                        }
                    }
                    GenericParam::Const { name, .. } => {
                        if let Some(&(val, _)) = isub.consts.get(name) {
                            mono_args.push(MonoArg::Const(val));
                        }
                    }
                }
            }
        }
        for (k, v) in fn_subst.types {
            full_subst.types.insert(k, v);
        }
        for (k, v) in fn_subst.consts {
            full_subst.consts.insert(k, v);
        }
        mono_args.extend(fn_mono_args);

        let fid = self.sema.instantiate_mono_fn(
            key, mono_args, tpl_mod, tpl_file, self_ty, decl, attrs, full_subst, span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();

        let mut hargs = Vec::with_capacity(sig.params.len());
        let arg_param_offset = if let Some((hrecv, recv_span)) = self_recv {
            let (want_ref, want_mut) = self_param_info.unwrap();
            let base_ty = self_ty.unwrap_or(hrecv.ty);
            let Some(&self_pt) = sig.params.first() else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "method `{}` signature is missing `self` parameter",
                        decl.name
                    ),
                ));
            };
            let self_arg =
                self.coerce_self_receiver(hrecv, recv_span, base_ty, want_ref, want_mut, self_pt)?;
            hargs.push(self_arg);
            1
        } else {
            0
        };
        for (ha_opt, &pt) in checked_args
            .into_iter()
            .zip(sig.params[arg_param_offset..].iter())
        {
            hargs.push(self.coerce_expr(ha_opt.unwrap(), pt)?);
        }

        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_partial_type_exprs(
        &mut self,
        pat_te: &TypeExpr,
        pat_mod: usize,
        conc_te: &TypeExpr,
        conc_mod: usize,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        self_ty: Option<TypeId>,
    ) {
        if matches!(conc_te.kind, TypeExprKind::Infer) {
            return;
        }
        if !super::ast_util::type_expr_has_infer(conc_te) {
            if let Ok(tid) = self.sema.resolve_type(conc_te, conc_mod, self.self_ty) {
                self.sema.unify_type_expr(
                    pat_te, tid, generics, inf_types, inf_consts, pat_mod, self_ty,
                );
            }
            return;
        }
        match (&pat_te.kind, &conc_te.kind) {
            (
                TypeExprKind::Path {
                    segs: psegs,
                    args: pargs,
                },
                TypeExprKind::Path {
                    segs: csegs,
                    args: cargs,
                },
            ) if pargs.len() == cargs.len()
                && !pargs.is_empty()
                && (self.sema.resolve_generic_type_path(psegs, pat_mod)
                    == self.sema.resolve_generic_type_path(csegs, conc_mod)
                    || psegs.last() == csegs.last()) =>
            {
                for (pa, ca) in pargs.iter().zip(cargs.iter()) {
                    if let (GenericArg::Type(pt), GenericArg::Type(ct)) = (pa, ca) {
                        self.unify_partial_type_exprs(
                            pt, pat_mod, ct, conc_mod, generics, inf_types, inf_consts, self_ty,
                        );
                    }
                }
            }
            (TypeExprKind::Tuple(ps), TypeExprKind::Tuple(cs)) if ps.len() == cs.len() => {
                for (pt, ct) in ps.iter().zip(cs.iter()) {
                    self.unify_partial_type_exprs(
                        pt, pat_mod, ct, conc_mod, generics, inf_types, inf_consts, self_ty,
                    );
                }
            }
            (TypeExprKind::Ref { inner: pt, .. }, TypeExprKind::Ref { inner: ct, .. })
            | (TypeExprKind::Slice(pt), TypeExprKind::Slice(ct))
            | (TypeExprKind::Array(pt, _), TypeExprKind::Array(ct, _)) => {
                self.unify_partial_type_exprs(
                    pt, pat_mod, ct, conc_mod, generics, inf_types, inf_consts, self_ty,
                );
            }
            _ => {}
        }
    }

    pub(super) fn unwrap_generic_type_alias(&self, mut gid: GenericTypeId) -> GenericTypeId {
        for _ in 0..8 {
            let tpl = &self.sema.generic_types[gid.0 as usize];
            if let GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { segs, .. },
                ..
            }) = &tpl.kind
                && let Some(next_gid) = self.sema.resolve_generic_type_path(segs, tpl.mod_id)
                && next_gid != gid
            {
                gid = next_gid;
                continue;
            }
            break;
        }
        gid
    }

    pub(super) fn unwrap_generic_type_alias_with_args(
        &mut self,
        gid: GenericTypeId,
        explicit_args: &[GenericArg],
        span: Span,
    ) -> Result<(GenericTypeId, Vec<Option<MonoArg>>), RustError> {
        let mut cur_gid = gid;
        let init_tpl = self.sema.generic_types[cur_gid.0 as usize].clone();
        let mut cur_args: Vec<Option<MonoArg>> = Vec::with_capacity(init_tpl.generics.len());
        for (i, gp) in init_tpl.generics.iter().enumerate() {
            let resolved = match (gp, explicit_args.get(i)) {
                (GenericParam::Type { .. }, Some(GenericArg::Type(te)))
                    if !type_expr_has_infer(te) =>
                {
                    Some(MonoArg::Type(self.sema.resolve_type(
                        te,
                        self.mod_id,
                        self.self_ty,
                    )?))
                }
                (GenericParam::Const { ty, .. }, Some(earg @ GenericArg::Const(_))) => {
                    let cty = self.sema.resolve_type(ty, init_tpl.mod_id, None)?;
                    let val = self.sema.eval_generic_const_arg(
                        earg,
                        cty,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    Some(MonoArg::Const(val))
                }
                _ => None,
            };
            cur_args.push(resolved);
        }
        for _ in 0..8 {
            let tpl = self.sema.generic_types[cur_gid.0 as usize].clone();
            let GenericTypeKind::Alias(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs,
                        args: alias_args,
                    },
                ..
            }) = &tpl.kind
            else {
                break;
            };
            let Some(next_gid) = self.sema.resolve_generic_type_path(segs, tpl.mod_id) else {
                break;
            };
            if next_gid == cur_gid {
                break;
            }
            let next_gens = self.sema.generic_types[next_gid.0 as usize]
                .generics
                .clone();
            let next_mod = self.sema.generic_types[next_gid.0 as usize].mod_id;
            let mut subst = SubstEnv::default();
            let mut unbound: Vec<String> = Vec::new();
            for (gp, ma_opt) in tpl.generics.iter().zip(cur_args.iter()) {
                match (gp, ma_opt) {
                    (GenericParam::Type { name, .. }, Some(MonoArg::Type(tid))) => {
                        subst.types.insert(name.clone(), *tid);
                    }
                    (GenericParam::Const { name, ty, .. }, Some(MonoArg::Const(v))) => {
                        let cty = self
                            .sema
                            .resolve_type(ty, tpl.mod_id, None)
                            .unwrap_or(TY_USIZE);
                        subst.consts.insert(name.clone(), (*v, cty));
                    }
                    (GenericParam::Type { name, .. } | GenericParam::Const { name, .. }, None) => {
                        unbound.push(name.clone());
                    }
                    _ => {}
                }
            }
            let mut next_args: Vec<Option<MonoArg>> = Vec::with_capacity(next_gens.len());
            self.sema.push_subst(subst);
            for (i, ngp) in next_gens.iter().enumerate() {
                let resolved = match (ngp, alias_args.get(i)) {
                    (GenericParam::Type { .. }, Some(GenericArg::Type(te)))
                        if !type_expr_has_infer(te)
                            && !unbound.iter().any(|u| type_expr_mentions_ident(te, u)) =>
                    {
                        self.sema
                            .resolve_type(te, tpl.mod_id, None)
                            .ok()
                            .map(MonoArg::Type)
                    }
                    (GenericParam::Const { ty, .. }, Some(earg @ GenericArg::Const(_))) => {
                        if let Ok(cty) = self.sema.resolve_type(ty, next_mod, None) {
                            self.sema
                                .eval_generic_const_arg(earg, cty, tpl.mod_id, None, span)
                                .ok()
                                .map(MonoArg::Const)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                next_args.push(resolved);
            }
            self.sema.pop_subst();
            cur_gid = next_gid;
            cur_args = next_args;
        }
        Ok((cur_gid, cur_args))
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_fn_bound_ret(
        &mut self,
        pte: &TypeExpr,
        arg_ty: TypeId,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        self_ty: Option<TypeId>,
    ) {
        let unwrapped_arg_ty = if !self.sema.closures.contains_key(&arg_ty)
            && !matches!(self.sema.types.get(arg_ty), TypeKind::FnPtr(_))
            && let TypeKind::Struct(st) = self.sema.types.get(arg_ty)
            && st.is_tuple
            && st.fields.len() == 1
        {
            st.fields[0].ty
        } else {
            arg_ty
        };
        let actual_ret = self
            .sema
            .closures
            .get(&unwrapped_arg_ty)
            .map(|cl| cl.ret)
            .or_else(|| match self.sema.types.get(unwrapped_arg_ty) {
                TypeKind::FnPtr(fp) => Some(fp.ret),
                _ => None,
            });
        let Some(cl_ret) = actual_ret else {
            return;
        };
        let unwrapped = match &pte.kind {
            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
            _ => pte,
        };
        if let TypeExprKind::Path { segs, args: pargs } = &unwrapped.kind
            && segs.len() == 1
            && pargs.is_empty()
            && let Some(ret_te) = generics.iter().find_map(|g| match g {
                GenericParam::Type {
                    name,
                    fn_bound: Some(fb),
                    ..
                } if name == &segs[0] => fb.ret.as_deref().cloned(),
                _ => None,
            })
        {
            let (unify_mod, unify_te) = self.expand_type_alias_for_unify(tpl_mod, ret_te);
            if cl_ret == TY_NEVER
                && let TypeExprKind::Path {
                    segs: rsegs,
                    args: rargs,
                } = &unify_te.kind
                && rsegs.len() == 1
                && rargs.is_empty()
                && generics
                    .iter()
                    .any(|g| matches!(g, GenericParam::Type { name, .. } if name == &rsegs[0]))
            {
                inf_types.entry(rsegs[0].clone()).or_insert(TY_NEVER);
            } else {
                self.sema.unify_type_expr(
                    &unify_te, cl_ret, generics, inf_types, inf_consts, unify_mod, self_ty,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn call_uninstantiated_assoc_fn(
        &mut self,
        imp_idx: usize,
        imp: &GenericImplTemplate,
        fdecl: &FnDecl,
        fattrs: &[Attr],
        prefilled_parent_args: &[Option<MonoArg>],
        explicit_fn_ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let mut param_tes: Vec<TypeExpr> = Vec::with_capacity(fdecl.params.len());
        for p in &fdecl.params {
            match p {
                FnParam::SelfParam {
                    is_ref,
                    is_mut,
                    span: psp,
                } => {
                    let base = imp.block.target.clone();
                    param_tes.push(if *is_ref {
                        TypeExpr {
                            kind: TypeExprKind::Ref {
                                mutable: *is_mut,
                                inner: Box::new(base),
                            },
                            span: *psp,
                        }
                    } else {
                        base
                    });
                }
                FnParam::Typed { ty, .. } => {
                    param_tes.push(replace_self_type_expr(ty, &imp.block.target));
                }
            }
        }
        if args.len() != param_tes.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "function `{}` expects {} argument(s), found {}",
                    fdecl.name,
                    param_tes.len(),
                    args.len()
                ),
            ));
        }

        let mut all_generics = imp.block.generics.clone();
        all_generics.extend(fdecl.generics.iter().cloned());

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        if !prefilled_parent_args.is_empty()
            && let TypeExprKind::Path {
                args: target_args, ..
            } = &imp.block.target.kind
        {
            for (targ, pre_opt) in target_args.iter().zip(prefilled_parent_args.iter()) {
                match (targ, pre_opt) {
                    (GenericArg::Type(tte), Some(MonoArg::Type(resolved))) => {
                        self.sema.unify_type_expr(
                            tte,
                            *resolved,
                            &imp.block.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            imp.mod_id,
                            None,
                        );
                    }
                    (
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Path { segs, args: pa },
                            ..
                        }),
                        Some(MonoArg::Const(val)),
                    ) if segs.len() == 1 && pa.is_empty() => {
                        if let Some(GenericParam::Const { name, ty, .. }) =
                            imp.block.generics.iter().find(|gp| {
                                matches!(gp, GenericParam::Const { name, .. } if name == &segs[0])
                            })
                        {
                            let cty = self.sema.resolve_type(ty, imp.mod_id, None)?;
                            inf_consts.insert(name.clone(), (*val, cty));
                        }
                    }
                    _ => {}
                }
            }
        }
        self.bind_explicit_generic_args(
            &fdecl.generics,
            explicit_fn_ty_args,
            &mut inf_types,
            &mut inf_consts,
            imp.mod_id,
            span,
        )?;
        if let Some(exp_ty) = expected
            && let Some(ret_te) = &fdecl.ret
            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
        {
            let ret_replaced = replace_self_type_expr(ret_te, &imp.block.target);
            self.sema.unify_type_expr(
                &ret_replaced,
                exp_ty,
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
                None,
            );
            inf_types.retain(|pname, &mut t| {
                if !self.sema.types.is_unsized(t) {
                    return true;
                }
                // Keep unsized `T` (e.g. `NonNull<[u8]>::new_unchecked(*mut [u8])`) unless
                // a parameter takes `T` directly by value (e.g. `Box::new(x: T)`).
                !param_tes.iter().any(|pte| {
                    matches!(&pte.kind, TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() && segs[0] == *pname)
                })
            });
        }
        let mut box_dyn_fn_sig: Option<(Vec<TypeId>, Option<TypeId>)> = None;
        let mut box_slice_elem_hint: Option<TypeId> = None;
        let mut box_dyn_inner: Option<TypeId> = None;
        if let Some(exp_ty) = expected
            && let Some(bin) = self.sema.box_inner_ty(exp_ty)
        {
            match self.sema.types.get(bin).clone() {
                TypeKind::DynTrait(dt) => {
                    if let Some((fparams, fret)) = dt.fn_sig {
                        box_dyn_fn_sig = Some((fparams, Some(fret)));
                    }
                    box_dyn_inner = Some(bin);
                }
                TypeKind::Slice(elem) => {
                    box_slice_elem_hint = Some(elem);
                }
                _ => {
                    let leaf = self.sema.types.peel_single_field_wrappers(bin);
                    if matches!(self.sema.types.get(leaf), TypeKind::DynTrait(_)) {
                        box_dyn_inner = Some(bin);
                    }
                }
            }
        }

        let mut checked_args: Vec<Option<HirExpr>> = vec![None; args.len()];
        for pass_untyped in [false, true] {
            for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
                if expr_is_closure_like(a) {
                    continue;
                }
                if is_untyped_num_lit(a) != pass_untyped {
                    continue;
                }
                let mut hint =
                    self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts);
                if hint.is_none() {
                    hint = self
                        .infer_empty_vec_from_into_iter_bound(
                            a,
                            pte,
                            &all_generics,
                            imp.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                        .or_else(|| {
                            self.infer_range_from_range_bounds_bound(
                                a,
                                pte,
                                &all_generics,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                        });
                }
                if hint.is_none()
                    && is_untyped_num_lit(a)
                    && let TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    } = &pte.kind
                    && psegs.len() == 1
                    && pargs.is_empty()
                    && let Some(GenericParam::Type {
                        trait_bound_args, ..
                    }) = all_generics.iter().find(
                        |gp| matches!(gp, GenericParam::Type { name, .. } if name == &psegs[0]),
                    )
                {
                    for (_, targs) in trait_bound_args {
                        if targs.len() == 1
                            && let GenericArg::Type(arg_te) = &targs[0]
                            && let Some(resolved_t) = self.try_resolve_under(
                                arg_te,
                                imp.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            )
                            && self.sema.types.is_numeric(resolved_t)
                        {
                            hint = Some(resolved_t);
                            break;
                        }
                    }
                }
                if hint.is_none()
                    && let Some(elem) = box_slice_elem_hint
                    && let ExprKind::Array(elems) = &a.kind
                {
                    hint = Some(self.sema.types.intern_array(elem, elems.len() as u64));
                }
                if hint.is_none()
                    && let Some(bin) = box_dyn_inner
                {
                    hint = self.infer_dyn_wrapper_arg_hint(a, bin);
                }
                let ha = self.check_generic_arg_expr(
                    a,
                    pte,
                    hint,
                    imp.mod_id,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                )?;
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &all_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                    None,
                );
                checked_args[i] = Some(ha);
            }
        }
        for (i, (a, pte)) in args.iter().zip(param_tes.iter()).enumerate() {
            if !expr_is_closure_like(a) {
                continue;
            }
            let exp_hint =
                self.try_resolve_under(pte, imp.mod_id, None, None, &inf_types, &inf_consts);
            let csig = self.closure_hint_for_param(
                pte,
                &all_generics,
                imp.mod_id,
                None,
                None,
                &inf_types,
                &inf_consts,
                fdecl.ret.as_ref().zip(expected),
            );
            let saved = self.expected_closure_sig.take();
            self.expected_closure_sig = csig.or_else(|| box_dyn_fn_sig.clone());
            let ha_res = self.check_expr(a, exp_hint);
            self.expected_closure_sig = saved;
            let ha = ha_res?;
            self.sema.unify_type_expr(
                pte,
                ha.ty,
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                imp.mod_id,
                None,
            );
            checked_args[i] = Some(ha);
        }

        self.propagate_trait_bound_args(&all_generics, &mut inf_types, &mut inf_consts, imp.mod_id);
        let (full_subst, mono_args) = self.finalize_generic_bindings(
            &fdecl.name,
            &all_generics,
            &inf_types,
            &inf_consts,
            imp.mod_id,
            span,
        )?;
        self.sema.push_subst(full_subst.clone());
        let target_res = self.sema.resolve_type(&imp.block.target, imp.mod_id, None);
        self.sema.pop_subst();
        let target_ty = target_res?;

        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::ImplMethod {
                impl_idx: imp_idx,
                method_name: fdecl.name.clone(),
            },
            mono_args,
            imp.mod_id,
            imp.file,
            Some(target_ty),
            fdecl,
            fattrs,
            full_subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();

        let mut hargs = Vec::with_capacity(args.len());
        for (ha_opt, &pt) in checked_args.into_iter().zip(sig.params.iter()) {
            hargs.push(self.coerce_expr(ha_opt.unwrap(), pt)?);
        }
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn instantiate_trait_method_direct(
        &mut self,
        impl_idx: usize,
        impl_subst: SubstEnv,
        fdecl: &FnDecl,
        fattrs: &[Attr],
        fn_mod: usize,
        fn_file: FileId,
        target_self: TypeId,
        method_name: &str,
        span: Span,
    ) -> Result<FnId, RustError> {
        let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
        let mut mono_args = Vec::with_capacity(impl_generics.len());
        for gp in &impl_generics {
            match gp {
                GenericParam::Type { name, .. } => {
                    if let Some(&tid) = impl_subst.types.get(name) {
                        mono_args.push(MonoArg::Type(tid));
                    }
                }
                GenericParam::Const { name, .. } => {
                    if let Some(&(val, _)) = impl_subst.consts.get(name) {
                        mono_args.push(MonoArg::Const(val));
                    }
                }
            }
        }
        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::TraitMethod {
                impl_idx,
                method_name: String::from(method_name),
            },
            mono_args,
            fn_mod,
            fn_file,
            Some(target_self),
            fdecl,
            fattrs,
            impl_subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        Ok(fid)
    }

    #[allow(clippy::too_many_arguments)]
    fn propagate_where_bounds(
        &mut self,
        where_assoc: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        where_traits: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        generics: &[GenericParam],
        tpl_mod: usize,
        self_ty: Option<TypeId>,
        base_subst: Option<&SubstEnv>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        for _ in 0..3 {
            let before = inf_types.len() + inf_consts.len();
            for (lhs_te, tpath, assoc_name, rhs_te) in where_assoc {
                let Some(lhs_ty) = self
                    .try_resolve_under(lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
                else {
                    continue;
                };
                let req_tid = self.sema.resolve_trait_path(tpath, tpl_mod);
                if let Some(actual) = self.sema.resolve_assoc_type(lhs_ty, req_tid, assoc_name) {
                    self.sema.unify_type_expr(
                        rhs_te, actual, generics, inf_types, inf_consts, tpl_mod, self_ty,
                    );
                }
            }
            for (lhs_te, tpath, targs) in where_traits {
                if self
                    .try_resolve_under(lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts)
                    .is_some()
                {
                    continue;
                }
                let Some(req_tid) = self.sema.resolve_trait_path(tpath, tpl_mod) else {
                    continue;
                };
                let mut req_targs = Vec::with_capacity(targs.len());
                let mut all_targs_ok = true;
                for ga in targs {
                    if let GenericArg::Type(ate) = ga {
                        if let Some(t) = self.try_resolve_under(
                            ate, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                        ) {
                            req_targs.push(t);
                        } else {
                            all_targs_ok = false;
                            break;
                        }
                    }
                }
                if !all_targs_ok || req_targs.is_empty() {
                    continue;
                }
                let lhs_outer_gid = match &lhs_te.kind {
                    TypeExprKind::Path { segs, .. } => {
                        self.sema.resolve_generic_type_path(segs, tpl_mod)
                    }
                    _ => None,
                };
                let n = self.sema.trait_impls.len();
                for idx in 0..n {
                    if self.sema.trait_impls[idx].trait_id != Some(req_tid) {
                        continue;
                    }
                    let imp = self.sema.trait_impls[idx].clone();
                    if let Some(lgid) = lhs_outer_gid
                        && let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind
                        && self.sema.resolve_generic_type_path(tsegs, imp.mod_id) != Some(lgid)
                    {
                        continue;
                    }
                    let Some((_, ref imp_targs)) = imp.block.trait_path else {
                        continue;
                    };
                    if imp_targs.len() != req_targs.len() {
                        continue;
                    }
                    let mut imp_inf_t = BTreeMap::new();
                    let mut imp_inf_c = BTreeMap::new();
                    for (ia, &rt) in imp_targs.iter().zip(req_targs.iter()) {
                        if let GenericArg::Type(ite) = ia {
                            self.sema.unify_type_expr(
                                ite,
                                rt,
                                &imp.block.generics,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                imp.mod_id,
                                None,
                            );
                        }
                    }
                    let all_imp_bound = imp.block.generics.iter().all(|gp| match gp {
                        GenericParam::Type { name, .. } => imp_inf_t.contains_key(name),
                        GenericParam::Const { name, .. } => imp_inf_c.contains_key(name),
                    });
                    if !all_imp_bound {
                        continue;
                    }
                    // Verify resolved impl trait args actually equal `req_targs`.
                    let mut targs_match = true;
                    for (ia, &rt) in imp_targs.iter().zip(req_targs.iter()) {
                        if let GenericArg::Type(ite) = ia
                            && self.try_resolve_under(
                                ite, imp.mod_id, None, None, &imp_inf_t, &imp_inf_c,
                            ) != Some(rt)
                        {
                            targs_match = false;
                            break;
                        }
                    }
                    if !targs_match {
                        continue;
                    }
                    if let Some(resolved_target) = self.try_resolve_under(
                        &imp.block.target,
                        imp.mod_id,
                        None,
                        None,
                        &imp_inf_t,
                        &imp_inf_c,
                    ) {
                        self.sema.unify_type_expr(
                            lhs_te,
                            resolved_target,
                            generics,
                            inf_types,
                            inf_consts,
                            tpl_mod,
                            self_ty,
                        );
                        if self
                            .try_resolve_under(
                                lhs_te, tpl_mod, self_ty, base_subst, inf_types, inf_consts,
                            )
                            .is_some()
                        {
                            break;
                        }
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
    }
}
