//! Quick bottom-up type inference for method-call expressions.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn quick_infer_method_call_expr_ty(
        &mut self,
        expr: &Expr,
        receiver: &Expr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
    ) -> Option<TypeId> {
        if method == "extend"
            && args.is_empty()
            && ty_args.len() == 1
            && let GenericArg::Type(te) = &ty_args[0]
            && !type_expr_has_infer(te)
            && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
            && self.sema.types.is_int(t)
        {
            return Some(t);
        }
        if matches!(method, "len_utf8" | "len_utf16" | "count") && args.is_empty() {
            return Some(TY_USIZE);
        }
        if method == "unwrap_or"
            && args.len() == 1
            && !is_untyped_int_expr(&args[0])
            && !is_untyped_float_expr(&args[0])
        {
            if let Some(rt) = self.quick_infer_expr_ty(receiver) {
                let inner_rt = self.sema.types.deref_inner(rt).unwrap_or(rt);
                if let TypeKind::Enum(et) = self.sema.types.get(inner_rt)
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                    && !self.sema.types.is_unsized(v.fields[0].ty)
                {
                    return Some(v.fields[0].ty);
                }
            }
            if let Some(dt) = self.quick_infer_expr_ty(&args[0])
                && !self.sema.types.is_unsized(dt)
            {
                return Some(dt);
            }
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
                    if let Some((_, imp_sub, fdecl, _, fn_mod, _)) =
                        self.sema.find_generic_impl_method(cur, method)
                        && matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                        && fdecl.generics.is_empty()
                        && let Some(ref ret_te) = fdecl.ret
                        && let Some(rt) = self.try_resolve_under(
                            ret_te,
                            fn_mod,
                            Some(cur),
                            Some(&imp_sub),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                    {
                        return Some(rt);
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
        if method == "parse_terminated" && args.len() == 2 && ty_args.is_empty() {
            let elem_ty_opt: Option<TypeId> = match &args[0].kind {
                ExprKind::Closure {
                    params: cparams,
                    body: cbody,
                    ..
                } if cparams.len() == 1 => {
                    let mark = self.hint_env.len();
                    if let Some(te) = &cparams[0].ty
                        && !type_expr_has_infer(te)
                        && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&cparams[0].pat, pt, "");
                    }
                    let body_ty = self.quick_infer_expr_ty(cbody).or_else(|| {
                        if let ExprKind::MethodCall(__mc) = &cbody.kind
                            && let MethodCallExpr {
                                method: bm,
                                ty_args: bta,
                                args: bargs,
                                ..
                            } = __mc.as_ref()
                            && bm == "parse"
                            && bargs.is_empty()
                            && bta.len() == 1
                            && let GenericArg::Type(tte) = &bta[0]
                            && !type_expr_has_infer(tte)
                        {
                            self.sema.resolve_type(tte, self.mod_id, self.self_ty).ok()
                        } else {
                            None
                        }
                    });
                    self.hint_env.truncate(mark);
                    body_ty.map(|bt| {
                        if let TypeKind::Enum(et) = self.sema.types.get(bt).clone()
                            && let Some(ok_v) = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ok" && v.fields.len() == 1)
                        {
                            ok_v.fields[0].ty
                        } else {
                            bt
                        }
                    })
                }
                _ => None,
            };
            if let Some(elem_ty) = elem_ty_opt
                && !self.sema.types.is_unsized(elem_ty)
                && let Some(res_gid) = self.sema.core_result_gid()
            {
                let cont_ty = self
                    .sema
                    .resolve_generic_type_path(
                        &[
                            String::from("syn"),
                            String::from("punctuated"),
                            String::from("Punctuated"),
                        ],
                        self.mod_id,
                    )
                    .and_then(|pgid| {
                        self.sema
                            .instantiate_generic_type_mono(
                                pgid,
                                vec![MonoArg::Type(elem_ty), MonoArg::Type(TY_UNIT)],
                                expr.span,
                            )
                            .ok()
                    })
                    .or_else(|| {
                        let vgid = self.sema.core_vec_gid()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                vgid,
                                vec![MonoArg::Type(elem_ty)],
                                expr.span,
                            )
                            .ok()
                    });
                if let Some(ct) = cont_ty
                    && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(ct), MonoArg::Type(TY_UNIT)],
                        expr.span,
                    )
                {
                    return Some(rt);
                }
            }
        }
        if method == "unwrap_or"
            && args.len() == 1
            && ty_args.is_empty()
            && !is_untyped_int_expr(&args[0])
            && !is_untyped_float_expr(&args[0])
        {
            if let Some(rt) = self.quick_infer_expr_ty(receiver) {
                let inner_rt = self.sema.types.deref_inner(rt).unwrap_or(rt);
                if let TypeKind::Enum(et) = self.sema.types.get(inner_rt)
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                    && v.fields[0].ty != TY_NEVER
                {
                    return Some(v.fields[0].ty);
                }
            }
            if let Some(vt) = self.quick_infer_expr_ty(&args[0])
                && vt != TY_NEVER
            {
                return Some(vt);
            }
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
                super::super::super::closures::collect_pat_bindings(&cp.pat, &mut pnames);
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
        if matches!(method, "sum" | "product")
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
        if method == "as_ref"
            && args.is_empty()
            && ty_args.is_empty()
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
        {
            let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let smart_inner = self
                .sema
                .box_inner_ty(base_rty)
                .or_else(|| self.sema.rc_inner_ty(base_rty))
                .or_else(|| {
                    let (gid, margs) = self.sema.mono_type_origin.get(&base_rty)?;
                    if self.sema.generic_types[gid.0 as usize].name == "Arc"
                        && let Some(MonoArg::Type(inner_t)) = margs.first()
                    {
                        Some(*inner_t)
                    } else {
                        None
                    }
                });
            if let Some(inner_t) = smart_inner {
                return Some(self.sema.types.intern_ref(false, inner_t));
            }
        }
        if matches!(method, "as_deref" | "as_deref_mut")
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
            if let Ok(opt_t) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(ref_t)], expr.span)
            {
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
                method,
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
            && let Ok(opt_ty) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(rty)], expr.span)
        {
            return Some(opt_ty);
        }
        if method == "to_string" {
            return self.sema.core_string_ty();
        }
        if method == "join"
            && args.len() == 1
            && matches!(args[0].kind, ExprKind::StrLit(_))
            && (matches!(
                &receiver.kind,
                ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
            ) || matches!(
                &receiver.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { method: rm, .. } = __mc.as_ref(); matches!(rm.as_str(), "collect" | "as_slice") })
                || self.quick_infer_expr_ty(receiver).is_some_and(|rty| {
                    let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                    self.sema.vec_elem_ty(inner).is_some()
                        || matches!(
                            self.sema.types.get(inner),
                            TypeKind::Slice(_) | TypeKind::Array { .. }
                        )
                }))
        {
            return self.sema.core_string_ty();
        }
        if method == "as_str" && args.is_empty() {
            if let Some(rty) = self.quick_infer_expr_ty(receiver) {
                let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                if let Some(fid) = self.sema.get_inherent_method(inner, "as_str") {
                    return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                }
                if matches!(self.sema.types.get(inner), TypeKind::Str)
                    || self.sema.is_string_ty(inner)
                {
                    return Some(TY_STR_REF);
                }
            } else {
                return Some(TY_STR_REF);
            }
        }
        if method == "as_bytes" && args.is_empty() {
            let sl = self.sema.types.intern_slice(TY_U8);
            return Some(self.sema.types.intern_ref(false, sl));
        }
        if matches!(method, "as_ptr" | "as_mut_ptr")
            && args.is_empty()
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
        {
            let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let elem = self
                .sema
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
        if method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
            && let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty)
            && let TypeKind::Array { elem, len } = *self.sema.types.get(base_rty)
        {
            let out_opt = match &args[0].kind {
                ExprKind::Closure { params, body, .. } if params.len() == 1 => {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, elem, "");
                    let r = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    r
                }
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
                {
                    self.sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .map(|fid| self.sema.fn_sigs[fid.0 as usize].ret)
                }
                _ => None,
            };
            if let Some(out_ty) = out_opt
                && !self.sema.types.is_unsized(out_ty)
            {
                return Some(self.sema.types.intern_array(out_ty, len));
            }
        }
        if method == "map"
            && args.len() == 1
            && ty_args.is_empty()
            && let ExprKind::Closure { params, body, .. } = &args[0].kind
            && params.len() == 1
            && let Some(rty) = self.quick_infer_expr_ty(receiver)
        {
            let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
            if let Some((gid, margs)) = self.sema.mono_type_origin.get(&base_rty).cloned() {
                let is_opt = Some(gid) == self.sema.core_option_gid();
                let is_res = Some(gid) == self.sema.core_result_gid();
                if (is_opt || is_res)
                    && let Some(&MonoArg::Type(in_ty)) = margs.first()
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&params[0].pat, in_ty, "");
                    let out_opt = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    if let Some(out_ty) = out_opt
                        && !self.sema.types.is_unsized(out_ty)
                    {
                        if is_opt
                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(out_ty)],
                                expr.span,
                            )
                        {
                            return Some(ot);
                        }
                        if is_res
                            && let Some(&MonoArg::Type(err_ty)) = margs.get(1)
                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(out_ty), MonoArg::Type(err_ty)],
                                expr.span,
                            )
                        {
                            return Some(rt);
                        }
                    }
                }
            }
        }
        if matches!(method, "map_or" | "map_or_else") && args.len() == 2 {
            let arg0_ty = if method == "map_or" {
                self.quick_infer_expr_ty(&args[0])
            } else if let ExprKind::Closure { params, body, .. } = &args[0].kind
                && params.is_empty()
            {
                self.quick_infer_expr_ty(body)
            } else {
                None
            };
            return arg0_ty.or_else(|| {
                if let ExprKind::Closure { params, body, .. } = &args[1].kind {
                    let mark = self.hint_env.len();
                    if params.len() == 1
                        && let Some(rty) = self.quick_infer_expr_ty(receiver)
                    {
                        let base_rty = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        if let TypeKind::Enum(et) = self.sema.types.get(base_rty).clone()
                            && let Some(pl) = et
                                .variants
                                .iter()
                                .find(|v| {
                                    matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1
                                })
                                .map(|v| v.fields[0].ty)
                        {
                            self.push_pat_hint_bindings(&params[0].pat, pl, "");
                        }
                    }
                    let res = self.quick_infer_expr_ty(body);
                    self.hint_env.truncate(mark);
                    res
                } else {
                    None
                }
            });
        }
        if matches!(method, "split_once" | "rsplit_once")
            && args.len() == 1
            && let Some(ogid) = self.sema.core_option_gid()
        {
            let pair = self.sema.types.intern_tuple(vec![TY_STR_REF, TY_STR_REF]);
            if let Ok(opt) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(pair)], expr.span)
            {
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
            && !matches!(
                segs.last().map(String::as_str),
                Some("Result" | "Option" | "SmallVec")
            )
            && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && let Some(elem) = self.infer_for_iter_elem_ty(receiver, false)
        {
            let eff_gid = self.unwrap_generic_type_alias(gid);
            let eff_name = self.sema.generic_types[eff_gid.0 as usize].name.as_str();
            if eff_name != "SmallVec" {
                let inner_arg = if let GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Slice(si),
                    ..
                }) = &pa[0]
                    && matches!(si.kind, TypeExprKind::Infer)
                {
                    self.sema.types.intern_slice(elem)
                } else if matches!(eff_name, "Box" | "Rc" | "Arc")
                    && matches!(
                        &pa[0],
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Infer,
                            ..
                        })
                    )
                {
                    self.sema.types.intern_slice(elem)
                } else {
                    elem
                };
                if let Ok(cty) = self.sema.instantiate_generic_type_mono(
                    gid,
                    vec![MonoArg::Type(inner_arg)],
                    expr.span,
                ) {
                    return Some(cty);
                }
            }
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
                        let Some(dt) = self.sema.resolve_assoc_type(hop, Some(deref_tid), "Target")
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
            && super::super::ast_util::is_bare_none_path(receiver)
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
        if method == "and_then"
            && args.len() == 1
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[0].kind
            && cparams.len() == 1
            && matches!(cparams[0].pat.kind, PatKind::Wildcard)
            && self.quick_infer_expr_ty(receiver).is_none()
            && let Some(res_ty) = self.quick_infer_expr_ty(cbody)
        {
            return Some(res_ty);
        }
        if matches!(method, "map_or" | "map_or_else")
            && args.len() == 2
            && let ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } = &args[1].kind
            && cparams.len() == 1
        {
            let recv_ok_ty = self.quick_infer_expr_ty(receiver).and_then(|rt| {
                let ir = self.sema.types.deref_inner(rt).unwrap_or(rt);
                match self.sema.types.get(ir) {
                    TypeKind::Enum(et) => et
                        .variants
                        .iter()
                        .find(|v| matches!(v.name.as_str(), "Some" | "Ok") && v.fields.len() == 1)
                        .map(|v| v.fields[0].ty),
                    _ => None,
                }
            });
            let mark = self.hint_env.len();
            if let Some(pt) = recv_ok_ty {
                self.push_pat_hint_bindings(&cparams[0].pat, pt, "");
            } else {
                self.push_pat_shadow_none(&cparams[0].pat, "");
            }
            let cty = self.quick_infer_expr_ty(cbody);
            self.hint_env.truncate(mark);
            if let Some(t) = cty
                && t != TY_NEVER
            {
                return Some(t);
            }
        }
        if matches!(
            method,
            "unwrap" | "expect" | "unwrap_unchecked" | "unwrap_or_default" | "unwrap_or_else"
        ) {
            let mut base = receiver;
            while let ExprKind::MethodCall(__mc) = &base.kind
                && let MethodCallExpr {
                    receiver: r2,
                    method: m2,
                    args: a2,
                    ..
                } = __mc.as_ref()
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
        if matches!(method, "next" | "next_back")
            && args.is_empty()
            && ty_args.is_empty()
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
        if matches!(method, "to_le_bytes" | "to_be_bytes" | "to_ne_bytes") && args.is_empty() {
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
            method,
            "trim"
                | "trim_start"
                | "trim_end"
                | "trim_matches"
                | "trim_start_matches"
                | "trim_end_matches"
        ) {
            return Some(TY_STR_REF);
        }
        if method == "find_map" && args.len() == 1 {
            let fm_ret = match &args[0].kind {
                ExprKind::Closure { body, .. } => self.quick_infer_expr_ty(body),
                _ => self.quick_infer_expr_ty(&args[0]).and_then(|ft| {
                    let fi = self.sema.types.deref_inner(ft).unwrap_or(ft);
                    if let Some(ci) = self.sema.closures.get(&fi) {
                        Some(ci.ret)
                    } else if let TypeKind::FnPtr(fp) = self.sema.types.get(fi) {
                        Some(fp.ret)
                    } else {
                        None
                    }
                }),
            };
            if let Some(rt) = fm_ret
                && self
                    .sema
                    .mono_type_origin
                    .get(&rt)
                    .is_some_and(|(og, _)| Some(*og) == self.sema.core_option_gid())
            {
                return Some(rt);
            }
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
            if let Some(to_owned_tid) = self.sema.core_trait_id("borrow", "ToOwned")
                && let Some(owned_t) =
                    self.sema
                        .resolve_assoc_type(inner_t, Some(to_owned_tid), "Owned")
            {
                return Some(owned_t);
            }
            return (!self.sema.types.is_unsized(inner_t)).then_some(inner_t);
        }
        if matches!(
            method,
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
        if matches!(method, "first" | "last" | "first_mut" | "last_mut") && args.is_empty() {
            let is_mut = matches!(method, "first_mut" | "last_mut");
            let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let elem = match self.sema.types.get(inner) {
                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                _ => self.sema.vec_elem_ty(inner).or_else(|| {
                    self.peek_deref_target_ty(inner)
                        .and_then(|dt| match self.sema.types.get(dt) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => self.sema.vec_elem_ty(dt),
                        })
                }),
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
            method,
            "split_first" | "split_first_mut" | "split_last" | "split_last_mut"
        ) && args.is_empty()
        {
            let is_mut = matches!(method, "split_first_mut" | "split_last_mut");
            let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let elem = match self.sema.types.get(inner) {
                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                _ => self.sema.vec_elem_ty(inner).or_else(|| {
                    self.peek_deref_target_ty(inner)
                        .and_then(|dt| match self.sema.types.get(dt) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => self.sema.vec_elem_ty(dt),
                        })
                }),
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
            method,
            "split_at"
                | "split_at_mut"
                | "split_at_checked"
                | "split_at_unchecked"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
        ) && args.len() == 1
        {
            let is_mut = matches!(
                method,
                "split_at_mut" | "split_at_mut_checked" | "split_at_mut_unchecked"
            );
            let is_checked = matches!(method, "split_at_checked" | "split_at_mut_checked");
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
        let is_opt_or_bound = self
            .sema
            .mono_type_origin
            .get(&rty)
            .is_some_and(|(gid, _)| {
                matches!(
                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                    "Option" | "Bound"
                )
            });
        if matches!(
            method,
            "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
        ) && args.len() == 1
            && matches!(args[0].kind, ExprKind::Range { .. })
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let elem =
                self.sema
                    .vec_elem_ty(inner_r)
                    .or_else(|| match self.sema.types.get(inner_r) {
                        TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                        TypeKind::Str => Some(TY_U8),
                        _ => None,
                    });
            if let Some(e) = elem {
                let is_mut = matches!(method, "get_mut" | "get_unchecked_mut");
                let sl = if matches!(self.sema.types.get(inner_r), TypeKind::Str) {
                    TY_STR
                } else {
                    self.sema.types.intern_slice(e)
                };
                let sl_ref = self.sema.types.intern_ref(is_mut, sl);
                if matches!(method, "get_unchecked" | "get_unchecked_mut") {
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
            method,
            "get" | "get_mut" | "get_unchecked" | "get_unchecked_mut"
        ) && args.len() == 1
            && !matches!(args[0].kind, ExprKind::Range { .. })
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            let inner_r = self.sema.types.deref_inner(rty).unwrap_or(rty);
            let is_mut = matches!(method, "get_mut" | "get_unchecked_mut");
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
                            let gname = self.sema.generic_types[gid.0 as usize].name.as_str();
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
                if matches!(method, "get_unchecked" | "get_unchecked_mut") {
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
            && matches!(method, "cloned" | "copied")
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
            && matches!(method, "cloned" | "copied")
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
            && let Ok(ct) =
                self.sema
                    .instantiate_generic_type_mono(cgid, vec![MonoArg::Type(rty)], expr.span)
        {
            return Some(ct);
        }
        if method == "chain"
            && args.len() == 1
            && let Some(cgid) = self.sema.resolve_generic_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("iter"),
                    String::from("Chain"),
                ],
                self.mod_id,
            )
        {
            let aty_opt = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                let is_bare_none = matches!(
                    &args[0].kind,
                    ExprKind::Path { segs, args: __pa }
                        if __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && segs.last().map(String::as_str) == Some("None")
                            && (segs.len() == 1 || segs[segs.len() - 2] == "Option")
                );
                if !is_bare_none {
                    return None;
                }
                let item_ty = self
                    .sema
                    .core_trait_id("iter", "Iterator")
                    .and_then(|it| self.sema.resolve_assoc_type(rty, Some(it), "Item"))?;
                let ogid = self.sema.core_option_gid()?;
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(item_ty)], args[0].span)
                    .ok()
            });
            if let Some(aty) = aty_opt {
                let b_iter = self
                    .sema
                    .core_trait_id("iter", "IntoIterator")
                    .and_then(|ii| self.sema.resolve_assoc_type(aty, Some(ii), "IntoIter"))
                    .unwrap_or(aty);
                if let Ok(ct) = self.sema.instantiate_generic_type_mono(
                    cgid,
                    vec![MonoArg::Type(rty), MonoArg::Type(b_iter)],
                    expr.span,
                ) {
                    return Some(ct);
                }
            }
        }
        if matches!(method, "next" | "next_back")
            && args.is_empty()
            && ty_args.is_empty()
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
        if method == "or_else"
            && args.len() == 1
            && self.sema.mono_type_origin.get(&rty).is_some_and(|(og, _)| {
                Some(*og) == self.sema.core_option_gid() || Some(*og) == self.sema.core_result_gid()
            })
        {
            return Some(rty);
        }
        if matches!(method, "find" | "rfind")
            && args.len() == 1
            && (self.sema.types.is_str_ref(rty)
                || self.sema.is_string_ty(rty)
                || self
                    .sema
                    .types
                    .deref_inner(rty)
                    .is_some_and(|i| self.sema.types.is_str_ref(i) || self.sema.is_string_ty(i)))
            && let Some(opt_gid) = self.sema.core_option_gid()
            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                opt_gid,
                vec![MonoArg::Type(TY_USIZE)],
                expr.span,
            )
        {
            return Some(ot);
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
            && let Ok(ot) =
                self.sema
                    .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(bt)], expr.span)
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
                && let Some(fid) = self.sema.get_inherent_method(owner, segs.last().unwrap())
            {
                return Some(self.sema.fn_sigs[fid.0 as usize].ret);
            }
        }
        if method == "call"
            && args.len() == 2
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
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
        if method == "unwrap_or_else"
            && args.len() == 1
            && let ExprKind::Path { segs, args: __pa } = &args[0].kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
        {
            let fret = self.sema.fn_sigs[fid.0 as usize].ret;
            if fret != TY_NEVER {
                return Some(fret);
            }
        }
        if matches!(method, "ok_or" | "ok_or_else")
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
            || self.sema.core_string_ty() == Some(self.sema.types.deref_inner(rty).unwrap_or(rty))
            || self.sema.core_trait_id("ops", "Deref").and_then(|dtid| {
                let base = self.sema.types.deref_inner(rty).unwrap_or(rty);
                self.sema.resolve_assoc_type(base, Some(dtid), "Target")
            }) == Some(TY_STR);
        if matches!(method, "strip_prefix" | "strip_suffix" | "strip_circumfix")
            && derefs_to_str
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
                _ => self.sema.vec_elem_ty(inner),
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
        if let TypeKind::Ptr { inner, .. } = self.sema.types.get(rty).clone() {
            match method {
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
        let int_rty = match self.sema.types.get(rty) {
            TypeKind::Ref { inner, .. } => *inner,
            _ => rty,
        };
        if self.sema.types.is_int(int_rty) {
            match method {
                "wrapping_add" | "wrapping_sub" | "wrapping_mul" | "wrapping_div"
                | "wrapping_rem" | "wrapping_shl" | "wrapping_shr" | "wrapping_neg"
                | "wrapping_abs" | "saturating_add" | "saturating_sub" | "saturating_mul"
                | "saturating_div" | "saturating_pow" | "saturating_neg" | "saturating_abs"
                | "rotate_left" | "rotate_right" | "swap_bytes" | "reverse_bits" | "to_le"
                | "to_be" | "from_le" | "from_be" | "abs" | "pow" | "min" | "max" | "clamp" => {
                    return Some(int_rty);
                }
                "count_ones" | "count_zeros" | "leading_zeros" | "trailing_zeros"
                | "leading_ones" | "trailing_ones" => return Some(TY_U32),
                "cast_unsigned" => {
                    let u = match self.sema.types.get(int_rty) {
                        TypeKind::Int(IntKind::I8 | IntKind::U8) => TY_U8,
                        TypeKind::Int(IntKind::I16 | IntKind::U16) => TY_U16,
                        TypeKind::Int(IntKind::I32 | IntKind::U32) => TY_U32,
                        TypeKind::Int(IntKind::I64 | IntKind::U64) => TY_U64,
                        TypeKind::Int(IntKind::I128 | IntKind::U128) => TY_U128,
                        TypeKind::Int(IntKind::Isize | IntKind::Usize) => TY_USIZE,
                        _ => int_rty,
                    };
                    return Some(u);
                }
                "cast_signed" => {
                    let s = match self.sema.types.get(int_rty) {
                        TypeKind::Int(IntKind::I8 | IntKind::U8) => TY_I8,
                        TypeKind::Int(IntKind::I16 | IntKind::U16) => TY_I16,
                        TypeKind::Int(IntKind::I32 | IntKind::U32) => TY_I32,
                        TypeKind::Int(IntKind::I64 | IntKind::U64) => TY_I64,
                        TypeKind::Int(IntKind::I128 | IntKind::U128) => TY_I128,
                        TypeKind::Int(IntKind::Isize | IntKind::Usize) => TY_ISIZE,
                        _ => int_rty,
                    };
                    return Some(s);
                }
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
            if let TypeKind::DynTrait(dt) = self.sema.types.get(cur).clone()
                && dt.trait_id < self.sema.traits.len()
            {
                let dsubst = self.sema.dyn_trait_subst(&dt);
                let mut tids = vec![TraitId(dt.trait_id as u32)];
                tids.extend(self.sema.collect_supertraits(TraitId(dt.trait_id as u32)));
                for tid in tids {
                    let Some(tr) = self.sema.traits.get(tid.0 as usize).cloned() else {
                        continue;
                    };
                    if let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == method && is_method_fn(f) => Some(f.clone()),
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
            let skip_inherent_tp = {
                let base_cur = self.sema.types.deref_inner(cur).unwrap_or(cur);
                let is_tp_recv = matches!(&receiver.kind, ExprKind::Field { .. })
                    || matches!(
                        &receiver.kind,
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() == 1
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && self.type_param_vars.contains(&segs[0])
                    );
                is_tp_recv
                    && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                        self.sema.subst_stack.last().is_some_and(|s| {
                            s.types.get(gname) == Some(&cur)
                                || s.types.get(gname) == Some(&base_cur)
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
                                && (self.sema.type_implements_trait(cur, *btid)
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
                            if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self") {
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
                                        GenericParam::Type(__tp)
                                            if let TypeGenericParam {
                                                name,
                                                fn_bound: Some(fb),
                                                ..
                                            } = __tp.as_ref()
                                                && name == pname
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
                                let saved_subst = core::mem::take(&mut self.sema.subst_stack);
                                self.sema.subst_stack.push(imp_subst.clone());
                                for (cp, fb_pte) in cparams.iter().zip(fb.params.iter()) {
                                    if let Ok(pty) =
                                        self.sema.resolve_type(fb_pte, imp_mod, Some(cur))
                                    {
                                        self.push_pat_hint_bindings(&cp.pat, pty, "");
                                    } else {
                                        let mut pnames = alloc::collections::BTreeSet::new();
                                        super::super::super::closures::collect_pat_bindings(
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
                        if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self") {
                            continue;
                        }
                        if let Some(arg_e) = args.get(non_self_idx) {
                            let is_block_or_closure = {
                                let mut ca = arg_e;
                                while let ExprKind::Block { block: cb, .. } = &ca.kind {
                                    if let Some(t) = cb.tail.as_deref() {
                                        ca = t;
                                    } else {
                                        break;
                                    }
                                }
                                matches!(ca.kind, ExprKind::Closure { .. })
                            };
                            if is_block_or_closure {
                                let fb_opt: Option<&FnBound> = match &pte.kind {
                                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                        ..
                                    } if psegs.len() == 1 && pargs.is_empty() => {
                                        let pname = psegs[0].as_str();
                                        fdecl.generics.iter().find_map(|gp| match gp {
                                            GenericParam::Type(__tp)
                                                if let TypeGenericParam {
                                                    name,
                                                    fn_bound: Some(fb),
                                                    ..
                                                } = __tp.as_ref()
                                                    && name == pname =>
                                            {
                                                Some(fb)
                                            }
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                };
                                if let Some(fb) = fb_opt {
                                    let mark = self.hint_env.len();
                                    let mut ca = arg_e;
                                    while let ExprKind::Block { block: cb, .. } = &ca.kind {
                                        for st in &cb.stmts {
                                            if let StmtKind::Let(__ls) = &st.kind
                                                && let LetStmt {
                                                    pat,
                                                    ty,
                                                    init: Some(ie),
                                                    ..
                                                } = __ls.as_ref()
                                            {
                                                let lt = ty
                                                    .as_ref()
                                                    .filter(|t| !type_expr_has_infer(t))
                                                    .and_then(|t| {
                                                        self.sema
                                                            .resolve_type(
                                                                t,
                                                                self.mod_id,
                                                                self.self_ty,
                                                            )
                                                            .ok()
                                                    })
                                                    .or_else(|| self.quick_infer_expr_ty(ie));
                                                if let Some(lt) = lt {
                                                    self.push_pat_hint_bindings(pat, lt, "");
                                                }
                                            }
                                        }
                                        if let Some(t) = cb.tail.as_deref() {
                                            ca = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let ExprKind::Closure {
                                        params: cparams,
                                        ret: cret,
                                        body: cbody,
                                        ..
                                    } = &ca.kind
                                    {
                                        for (cp, fb_pte) in cparams.iter().zip(fb.params.iter()) {
                                            if let Some(pty) = self.try_resolve_under(
                                                fb_pte,
                                                imp_mod,
                                                Some(cur),
                                                Some(&imp_subst),
                                                &fn_inf_t,
                                                &fn_inf_c,
                                            ) {
                                                self.push_pat_hint_bindings(&cp.pat, pty, "");
                                            } else if let PatKind::Ident {
                                                name: cp_name,
                                                subpat: None,
                                                ..
                                            } = &cp.pat.kind
                                                && let Some(cty) =
                                                    self.scan_expr_for_var_hint(cp_name, cbody)
                                            {
                                                self.sema.unify_type_expr(
                                                    fb_pte,
                                                    cty,
                                                    &fdecl.generics,
                                                    &mut fn_inf_t,
                                                    &mut fn_inf_c,
                                                    imp_mod,
                                                    Some(cur),
                                                );
                                                self.push_pat_hint_bindings(&cp.pat, cty, "");
                                            } else {
                                                self.push_pat_shadow_none(&cp.pat, "");
                                            }
                                        }
                                        let (is_async_body, rt) = if let ExprKind::Async(__ae) =
                                            &cbody.kind
                                            && let AsyncExpr {
                                                body: ab,
                                                ret: aret,
                                                ..
                                            } = __ae.as_ref()
                                        {
                                            let at = aret
                                                .as_deref()
                                                .or(cret.as_deref())
                                                .filter(|t| !type_expr_has_infer(t))
                                                .and_then(|t| {
                                                    self.sema
                                                        .resolve_type(t, self.mod_id, self.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    let amark = self.hint_env.len();
                                                    for st in &ab.stmts {
                                                        if let StmtKind::Let(__ls) = &st.kind
                                                            && let LetStmt {
                                                                pat,
                                                                ty,
                                                                init: Some(ie),
                                                                ..
                                                            } = __ls.as_ref()
                                                        {
                                                            let lt = ty
                                                                .as_ref()
                                                                .filter(|t| !type_expr_has_infer(t))
                                                                .and_then(|t| {
                                                                    self.sema
                                                                        .resolve_type(
                                                                            t,
                                                                            self.mod_id,
                                                                            self.self_ty,
                                                                        )
                                                                        .ok()
                                                                })
                                                                .or_else(|| {
                                                                    self.quick_infer_expr_ty(ie)
                                                                });
                                                            if let Some(lt) = lt {
                                                                self.push_pat_hint_bindings(
                                                                    pat, lt, "",
                                                                );
                                                            }
                                                        }
                                                    }
                                                    let t = ab.tail.as_deref().and_then(|te| {
                                                        self.quick_infer_expr_ty(te)
                                                    });
                                                    self.hint_env.truncate(amark);
                                                    t
                                                });
                                            (true, at)
                                        } else {
                                            (false, self.quick_infer_expr_ty(cbody))
                                        };
                                        self.hint_env.truncate(mark);
                                        if let Some(fb_ret) = fb.ret.as_deref()
                                            && let Some(rt) = rt
                                        {
                                            let mut unified_fut = false;
                                            if is_async_body
                                                && let TypeExprKind::Path {
                                                    segs: rsegs,
                                                    args: rargs,
                                                } = &fb_ret.kind
                                                && rsegs.len() == 1
                                                && rargs.is_empty()
                                                && let Some(GenericParam::Type(__tp)) = fdecl.generics.iter().find(|gp| {
                                                    matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &rsegs[0] })
                                                }) && let TypeGenericParam {
                                                    assoc_bounds, ..
                                                } = __tp.as_ref()
                                                && let Some((_, _, out_te)) =
                                                    assoc_bounds.iter().find(|(tp, an, _)| {
                                                        tp.last().map(String::as_str)
                                                            == Some("Future")
                                                            && an == "Output"
                                                    })
                                            {
                                                self.sema.unify_type_expr(
                                                    out_te,
                                                    rt,
                                                    &fdecl.generics,
                                                    &mut fn_inf_t,
                                                    &mut fn_inf_c,
                                                    imp_mod,
                                                    Some(cur),
                                                );
                                                unified_fut = true;
                                            }
                                            if !unified_fut {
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
                                    } else {
                                        self.hint_env.truncate(mark);
                                    }
                                }
                            } else if let Some(at) = self.quick_infer_expr_ty(arg_e) {
                                if let TypeKind::FnPtr(fp) = self.sema.types.get(at).clone()
                                    && let Some(fb) = match &pte.kind {
                                        TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                                        TypeExprKind::Path {
                                            segs: psegs,
                                            args: pargs,
                                            ..
                                        } if psegs.len() == 1 && pargs.is_empty() => {
                                            let pname = psegs[0].as_str();
                                            fdecl.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type(__tp)
                                                    if let TypeGenericParam {
                                                        name,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } = __tp.as_ref()
                                                        && name == pname =>
                                                {
                                                    Some(fb)
                                                }
                                                _ => None,
                                            })
                                        }
                                        _ => None,
                                    }
                                {
                                    for (fb_pte, &fp_p) in fb.params.iter().zip(fp.params.iter()) {
                                        self.sema.unify_type_expr(
                                            fb_pte,
                                            fp_p,
                                            &fdecl.generics,
                                            &mut fn_inf_t,
                                            &mut fn_inf_c,
                                            imp_mod,
                                            Some(cur),
                                        );
                                    }
                                    if let Some(fb_ret) = fb.ret.as_deref() {
                                        self.sema.unify_type_expr(
                                            fb_ret,
                                            fp.ret,
                                            &fdecl.generics,
                                            &mut fn_inf_t,
                                            &mut fn_inf_c,
                                            imp_mod,
                                            Some(cur),
                                        );
                                    }
                                } else {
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
                        (GenericParam::Type(__tp), GenericArg::Type(te)) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                                fn_inf_t.insert(name.clone(), t);
                            } else {
                                ok_args = false;
                                break;
                            }
                        }
                        (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                            let ConstGenericParam { name, ty: cte, .. } = __cp.as_ref();
                            let cty = self
                                .sema
                                .resolve_type(cte, imp_mod, Some(cur))
                                .unwrap_or(TY_USIZE);
                            if let Ok((cv, _)) =
                                self.sema
                                    .eval_const_expr(ce, Some(cty), self.mod_id, self.self_ty)
                                && let Some(v) = cv.as_i128()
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
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name, .. } = __tp.as_ref();
                                        if let Some(&tid) = imp_subst.types.get(name) {
                                            mono_args.push(MonoArg::Type(tid));
                                        }
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name, .. } = __cp.as_ref();
                                        if let Some(&(val, _)) = imp_subst.consts.get(name) {
                                            mono_args.push(MonoArg::Const(val));
                                        }
                                    }
                                }
                            }
                            if let Ok(fid) = self.sema.instantiate_mono_fn(
                                MonoFnKey::ImplMethod {
                                    impl_idx,
                                    method_name: String::from(method),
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
                && let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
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
                && let Some(iter_ty) = self.sema.resolve_assoc_type(cur, Some(iitid), "IntoIter")
            {
                return Some(iter_ty);
            }
            // Respect explicit `Borrow<Q>` / `BorrowMut<Q>` / `AsRef<Q>` / `AsMut<Q>`
            // parameter/type bounds (e.g. `impl<Q, K> Equivalent<K> for Q where K: Borrow<Q>`)
            // instead of blindly guessing `impl<T> Borrow<T> for &T`.
            if matches!(method, "borrow" | "borrow_mut" | "as_ref" | "as_mut") && args.is_empty() {
                let is_mut = matches!(method, "borrow_mut" | "as_mut");
                let want_tid = match method {
                    "borrow" => self.sema.core_trait_id("borrow", "Borrow"),
                    "borrow_mut" => self.sema.core_trait_id("borrow", "BorrowMut"),
                    "as_ref" => self.sema.core_trait_id("convert", "AsRef"),
                    _ => self.sema.core_trait_id("convert", "AsMut"),
                };
                if let Some(wtid) = want_tid {
                    let recv_name = match &receiver.kind {
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() == 1
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty() =>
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
                    if method == "as_ref" {
                        let base = self.sema.types.deref_inner(cur).unwrap_or(cur);
                        if let Some((gid, margs)) = self.sema.mono_type_origin.get(&base)
                            && self.sema.generic_types[gid.0 as usize].name == "Cow"
                            && let Some(MonoArg::Type(inner_t)) = margs.first()
                        {
                            return Some(self.sema.types.intern_ref(false, *inner_t));
                        }
                    }
                    if matches!(method, "borrow" | "borrow_mut")
                        && self.sema.types.deref_inner(cur).is_some()
                    {
                        return None;
                    }
                }
            }
            let skip_blanket_borrow = matches!(method, "borrow" | "borrow_mut")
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
                for &tid in &scope_tids {
                    let tr = &self.sema.traits[tid.0 as usize];
                    if tr.decl.generics.is_empty()
                        && tr.decl.items.iter().any(|it| {
                            matches!(
                                it,
                                TraitItem::Fn(f)
                                    if f.name == method
                                        && is_method_fn(f)
                                        && f.params.len() == args.len() + 1
                            )
                        })
                        && let Some(m) = self.sema.find_trait_impl_method(cur, method, Some(tid))
                    {
                        found_tr = Some(m);
                        break;
                    }
                }
                if found_tr.is_none() {
                    self.sema.sync_trait_impl_index();
                    let mut gen_matches = Vec::new();
                    for &tid in &scope_tids {
                        let has_m = {
                            let tr = &self.sema.traits[tid.0 as usize];
                            !tr.decl.generics.is_empty()
                                && tr.decl.items.iter().any(|it| {
                                    matches!(
                                        it,
                                        TraitItem::Fn(f)
                                            if f.name == method
                                                && is_method_fn(f)
                                                && f.params.len() == args.len() + 1
                                    )
                                })
                        };
                        if !has_m {
                            continue;
                        }
                        let cands = self.sema.collect_trait_impl_candidates(tid, cur);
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
                            let matches_self = rt == Some(cur)
                                || (rt.is_none()
                                    && self
                                        .sema
                                        .match_impl_target(&blk.generics, &blk.target, cur, imp_mod)
                                        .is_some());
                            if matches_self {
                                matching_impls += 1;
                                if matching_impls > 1 {
                                    break;
                                }
                            }
                        }
                        if matching_impls == 1
                            && let Some(m) =
                                self.sema.find_trait_impl_method(cur, method, Some(tid))
                        {
                            gen_matches.push(m);
                        }
                    }
                    if gen_matches.len() == 1 {
                        found_tr = gen_matches.into_iter().next();
                    }
                }
                let deref_has_in_scope = found_tr.is_none()
                    && self.sema.types.deref_inner(cur).is_some_and(|inner| {
                        scope_tids.iter().any(|&tid| {
                            self.sema.traits[tid.0 as usize].decl.generics.is_empty()
                                && self
                                    .sema
                                    .find_trait_impl_method(inner, method, Some(tid))
                                    .is_some()
                        })
                    });
                if found_tr.is_none() && !deref_has_in_scope {
                    found_tr = self.sema.find_trait_impl_method(cur, method, None);
                }
                if let Some((impl_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) = found_tr
                    && is_method_fn(&fdecl)
                    && fdecl.params.len() == args.len() + 1
                    && !({
                        let skip_inner = match (self.sema.types.get(cur), fdecl.params.first()) {
                            (
                                TypeKind::Ref { mutable, inner },
                                Some(FnParam::SelfParam {
                                    is_ref: true,
                                    is_mut,
                                    ..
                                }),
                            ) if *mutable || !*is_mut => Some(*inner),
                            _ => None,
                        };
                        skip_inner.is_some_and(|inner| {
                            let tid = self.sema.trait_impls[impl_idx].trait_id;
                            self.sema
                                .find_trait_impl_method(inner, method, tid)
                                .is_some()
                        })
                    })
                {
                    let Some(ref ret_te) = fdecl.ret else {
                        return Some(TY_UNIT);
                    };
                    let mut fn_inf_t = BTreeMap::new();
                    let mut fn_inf_c = BTreeMap::new();
                    let mut ok_args = true;
                    for (gp, ga) in fdecl.generics.iter().zip(ty_args.iter()) {
                        match (gp, ga) {
                            (GenericParam::Type(__tp), GenericArg::Type(te)) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                                {
                                    fn_inf_t.insert(name.clone(), t);
                                } else {
                                    ok_args = false;
                                    break;
                                }
                            }
                            (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                                let ConstGenericParam { name, ty: cte, .. } = __cp.as_ref();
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
                            TypeExprKind::Tuple(es) => es.iter().any(|e| mentions_any(e, names)),
                            _ => false,
                        }
                    }
                    let unbound_gnames: Vec<&str> = fdecl
                        .generics
                        .iter()
                        .filter_map(|gp| match gp {
                            GenericParam::Type(__tp)
                                if let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !fn_inf_t.contains_key(name) =>
                            {
                                Some(name.as_str())
                            }
                            GenericParam::Const(__cp)
                                if let ConstGenericParam { name, .. } = __cp.as_ref()
                                    && !fn_inf_c.contains_key(name) =>
                            {
                                Some(name.as_str())
                            }
                            _ => None,
                        })
                        .collect();
                    if ok_args
                        && (unbound_gnames.is_empty() || !mentions_any(ret_te, &unbound_gnames))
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
                        let impl_gens = self.sema.trait_impls[impl_idx].block.generics.clone();
                        let mut mono_args = Vec::with_capacity(impl_gens.len());
                        for gp in &impl_gens {
                            match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    if let Some(&tid) = imp_subst.types.get(name) {
                                        mono_args.push(MonoArg::Type(tid));
                                    }
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    if let Some(&(val, _)) = imp_subst.consts.get(name) {
                                        mono_args.push(MonoArg::Const(val));
                                    }
                                }
                            }
                        }
                        if let Ok(fid) = self.sema.instantiate_mono_fn(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: String::from(method),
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
                && let Some(dt) = self.sema.resolve_assoc_type(cur, Some(deref_tid), "Target")
                && dt != cur
            {
                cur = dt;
                continue;
            }
            break;
        }
        None
    }
}
