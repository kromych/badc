//! Unwrapping variable uses through `From`/`Into`, generic methods/calls, and compound expressions.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn unwrap_var_use_from(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "into"
                    && args.is_empty()
                    && let Some((gid, mono_args)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "Poll"
                    && let Some(&MonoArg::Type(inner)) = mono_args.first() =>
            {
                self.unwrap_var_use(receiver, name, inner)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "into"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "into"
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
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref()
                    && ((ty_args.is_empty()
                        && args.is_empty()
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
                        ) && self
                            .sema
                            .mono_type_origin
                            .get(&expected)
                            .is_some_and(|(g, _)| {
                                Some(*g) == self.sema.core_result_gid()
                                    || Some(*g) == self.sema.core_option_gid()
                            }))))
                        || self.hint_target_gid.is_some()
                        || self.sema.mono_type_origin.contains_key(&expected)) =>
            {
                if ty_args.is_empty()
                    && args.is_empty()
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
                    )))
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
                    // `writer.into_inner().into_inner()` with `hint_ctor_chain = [DeflateEncoder, Cursor]`
                    // expecting `Vec<u8>` -> `Cursor<Vec<u8>>` -> `DeflateEncoder<Cursor<Vec<u8>>>`.
                    if method == "into_inner" && self.hint_ctor_chain.len() >= 2 {
                        let mut depth = 1usize;
                        let mut cur = receiver.as_ref();
                        while let ExprKind::MethodCall(__mc) = &cur.kind
                            && let MethodCallExpr {
                                receiver: r2,
                                method: m2,
                                ty_args: ta2,
                                args: a2,
                                ..
                            } = __mc.as_ref()
                        {
                            if m2 == "into_inner" && ta2.is_empty() && a2.is_empty() {
                                depth += 1;
                                cur = r2.as_ref();
                            } else {
                                break;
                            }
                        }
                        if depth == self.hint_ctor_chain.len() && is_var_path(cur, name) {
                            self.sema.sync_generic_impl_index();
                            let chain = self.hint_ctor_chain.clone();
                            let mut cur_ty = expected;
                            let mut chain_ok = true;
                            for &cgid in chain.iter().rev() {
                                let cands = self
                                    .sema
                                    .generic_impl_by_gid_method
                                    .get(&(cgid, String::from("into_inner")))
                                    .cloned()
                                    .unwrap_or_default();
                                let mut next_ty: Option<TypeId> = None;
                                for (gi, item_idx) in cands {
                                    let (imp_mod, imp_gens, imp_target, ret_te) = {
                                        let imp = &self.sema.generic_impls[gi];
                                        let ItemKind::Fn(f) = &imp.block.items[item_idx].kind
                                        else {
                                            continue;
                                        };
                                        if !f.generics.is_empty() || f.params.len() != 1 {
                                            continue;
                                        }
                                        let Some(rt) = f.ret.clone() else {
                                            continue;
                                        };
                                        (
                                            imp.mod_id,
                                            imp.block.generics.clone(),
                                            imp.block.target.clone(),
                                            rt,
                                        )
                                    };
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        &ret_te, cur_ty, &imp_gens, &mut inf_t, &mut inf_c,
                                        imp_mod, None,
                                    );
                                    if (!inf_t.is_empty() || !inf_c.is_empty())
                                        && let Some(rty) = self.try_resolve_under(
                                            &imp_target,
                                            imp_mod,
                                            None,
                                            None,
                                            &inf_t,
                                            &inf_c,
                                        )
                                    {
                                        next_ty = Some(rty);
                                        break;
                                    }
                                }
                                if let Some(nt) = next_ty {
                                    cur_ty = nt;
                                } else {
                                    chain_ok = false;
                                    break;
                                }
                            }
                            if chain_ok {
                                return Some(cur_ty);
                            }
                        }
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
                        let fdecl_opt = self.sema.generic_impls[idx].block.items.iter().find_map(
                            |it| match &it.kind {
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
                            },
                        );
                        let Some(Some(ret_te)) = fdecl_opt else {
                            continue;
                        };
                        let imp_mod = self.sema.generic_impls[idx].mod_id;
                        let imp_gens = self.sema.generic_impls[idx].block.generics.clone();
                        let imp_target = self.sema.generic_impls[idx].block.target.clone();
                        let imp_where_tb = self.sema.generic_impls[idx]
                            .block
                            .where_trait_bounds
                            .clone();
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
                            let chk_subst = SubstEnv {
                                types: inf_types,
                                consts: inf_consts,
                                ..SubstEnv::default()
                            };
                            if !self.sema.satisfies_subst_bounds_for_self(
                                &chk_subst,
                                &imp_gens,
                                imp_mod,
                                Some(recv_ty),
                                0,
                            ) || !self.sema.satisfies_where_trait_bounds(
                                &chk_subst,
                                &imp_gens,
                                &imp_where_tb,
                                imp_mod,
                                Some(recv_ty),
                                0,
                            ) {
                                continue;
                            }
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
                }
                if !(self.hint_target_gid.is_some()
                    || self.sema.mono_type_origin.contains_key(&expected))
                {
                    return None;
                }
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
                self.sema.sync_trait_impl_index();
                let opt_inner = self.sema.core_option_gid().and_then(|ogid| {
                    let (eg, ma) = self.sema.mono_type_origin.get(&expected)?;
                    if *eg == ogid
                        && self
                            .sema
                            .trait_impl_by_generic_target
                            .contains_key(&(ogid, method.clone()))
                        && let Some(&MonoArg::Type(inner)) = ma.first()
                    {
                        Some((ogid, inner))
                    } else {
                        None
                    }
                });
                let direct_tgid = self
                    .hint_target_gid
                    .map(|g| self.unwrap_generic_type_alias(g))
                    .filter(|&tgid| opt_inner.is_none_or(|(ogid, _)| tgid != ogid));
                let (wrap_opt_gid, target_expected, cand_idxs) = if let Some(tgid) = direct_tgid {
                    let cands = if self
                        .sema
                        .find_generic_impl_for_type_template(tgid, method)
                        .is_some()
                    {
                        Vec::new()
                    } else {
                        self.sema
                            .trait_impl_by_generic_target
                            .get(&(tgid, method.clone()))
                            .cloned()
                            .unwrap_or_default()
                    };
                    (None, expected, cands)
                } else {
                    let cands = self
                        .sema
                        .trait_impl_method_index
                        .get(method)
                        .map(|b| b.1.clone())
                        .unwrap_or_default();
                    if let Some((ogid, inner)) = opt_inner {
                        (Some(ogid), inner, cands)
                    } else {
                        (None, expected, cands)
                    }
                };
                let mut matched_recv: Option<TypeId> = None;
                let mut ambiguous = false;
                for idx in cand_idxs {
                    if let Some(tid) = self.sema.trait_impls[idx].trait_id {
                        let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                        let in_scope = self.sema.modules[self.mod_id]
                            .traits
                            .values()
                            .any(|&t| t == tid)
                            || tr_mod == self.mod_id
                            || self.sema.is_in_core_module(tr_mod)
                            || self.impl_trait_id.is_some_and(|itid| {
                                self.sema.collect_supertraits(itid).contains(&tid)
                            });
                        if !in_scope {
                            continue;
                        }
                    }
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let imp_target = self.sema.trait_impls[idx].block.target.clone();
                    let imp_gens = self.sema.trait_impls[idx].block.generics.clone();
                    if imp_gens.is_empty() {
                        continue;
                    }
                    if let Some(ogid) = wrap_opt_gid
                        && let TypeExprKind::Path { segs, .. } = &imp_target.kind
                        && self
                            .sema
                            .resolve_generic_type_path(segs, imp_mod)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == Some(ogid)
                    {
                        continue;
                    }
                    let Some(tid) = self.sema.trait_impls[idx].trait_id else {
                        continue;
                    };
                    let trait_decl = self.sema.traits[tid.0 as usize].decl.clone();
                    let impl_ret_opt =
                        self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::Fn(f)
                                    if f.name == *method
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                                        && f.params.len() == args.len() + 1 =>
                                {
                                    f.ret.clone()
                                }
                                _ => None,
                            });
                    let ret_te_opt = impl_ret_opt.or_else(|| {
                        trait_decl.items.iter().find_map(|it| match it {
                            TraitItem::Fn(f)
                                if f.name == *method
                                    && matches!(
                                        f.params.first(),
                                        Some(FnParam::SelfParam { .. })
                                    )
                                    && f.params.len() == args.len() + 1 =>
                            {
                                f.ret.clone()
                            }
                            _ => None,
                        })
                    });
                    let Some(ret_te) = ret_te_opt else {
                        continue;
                    };
                    // Map trait type parameter names and `Self::Assoc` to the impl's types
                    // (e.g. `impl<X> Distribution<X> for Uniform<X>` -> `T => X`,
                    // `impl<T> ClaimVar for WriteVar<T> { type Claimed = ClaimedWriteVar<T>; }`).
                    let mut mapped_ret = ret_te;
                    if let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &mapped_ret.kind
                        && rsegs.len() == 2
                        && rsegs[0] == "Self"
                        && rargs.is_empty()
                        && let Some(assoc_te) = self.sema.trait_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::TypeAlias(__ta)
                                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                        && name == &rsegs[1] =>
                                {
                                    Some(ty.clone())
                                }
                                _ => None,
                            })
                    {
                        mapped_ret = assoc_te;
                    }
                    if let Some((_, ref imp_targs)) = self.sema.trait_impls[idx].block.trait_path {
                        match &mapped_ret.kind {
                            TypeExprKind::Path {
                                segs: rsegs,
                                args: rargs,
                            } if rsegs.len() == 1 && rargs.is_empty() => {
                                for (tgp, ita) in trait_decl.generics.iter().zip(imp_targs.iter()) {
                                    if let (GenericParam::Type(__tp), GenericArg::Type(ite)) =
                                        (tgp, ita)
                                        && let TypeGenericParam { name: tgn, .. } = __tp.as_ref()
                                        && tgn == &rsegs[0]
                                    {
                                        mapped_ret = ite.clone();
                                        break;
                                    }
                                }
                            }
                            TypeExprKind::Ref { mutable, inner }
                                if matches!(
                                    &inner.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty()
                                ) =>
                            {
                                let TypeExprKind::Path { segs: rsegs, .. } = &inner.kind else {
                                    unreachable!()
                                };
                                for (tgp, ita) in trait_decl.generics.iter().zip(imp_targs.iter()) {
                                    if let (GenericParam::Type(__tp), GenericArg::Type(ite)) =
                                        (tgp, ita)
                                        && let TypeGenericParam { name: tgn, .. } = __tp.as_ref()
                                        && tgn == &rsegs[0]
                                    {
                                        mapped_ret = TypeExpr {
                                            kind: TypeExprKind::Ref {
                                                mutable: *mutable,
                                                inner: Box::new(ite.clone()),
                                            },
                                            span: mapped_ret.span,
                                        };
                                        break;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &mapped_ret,
                        target_expected,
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
                        if direct_tgid.is_some() {
                            if let Some(t) = self.unwrap_var_use(receiver, name, recv_ty) {
                                return Some(t);
                            }
                        } else if let Some(prev) = matched_recv {
                            if prev != recv_ty {
                                ambiguous = true;
                                break;
                            }
                        } else {
                            matched_recv = Some(recv_ty);
                        }
                    }
                }
                if !ambiguous && let Some(recv_ty) = matched_recv {
                    let final_recv_ty = if let Some(ogid) = wrap_opt_gid {
                        self.sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(recv_ty)],
                                expr.span,
                            )
                            .ok()?
                    } else {
                        recv_ty
                    };
                    return self.unwrap_var_use(receiver, name, final_recv_ty);
                }
                None
            }
            ExprKind::MethodCall(__mc4)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc4.as_ref()
                    && method == "collect"
                    && args.is_empty()
                    && let Some(item_ty) = self.sema.vec_elem_ty(expected)
                    && let ExprKind::MethodCall(__mc) = &receiver.kind
                    && let MethodCallExpr {
                        receiver: iter_recv,
                        method: map_m,
                        args: map_args,
                        ..
                    } = __mc.as_ref()
                    && map_m == "map"
                    && map_args.len() == 1
                    && let ExprKind::Closure {
                        params: cparams,
                        body: cbody,
                        ..
                    } = &map_args[0].kind
                    && cparams.len() == 1
                    && !pat_binds_name(&cparams[0].pat, name)
                    && expr_mentions_ident(cbody, name) =>
            {
                let mark = self.hint_env.len();
                if let Some(elem_ty) = self.infer_for_iter_elem_ty(iter_recv, true) {
                    self.push_pat_hint_bindings(&cparams[0].pat, elem_ty, name);
                }
                let res = self.unwrap_var_use(cbody, name, item_ty);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "map"
                    && args.len() == 1
                    && let Some((ogid, omargs)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && Some(self.unwrap_generic_type_alias(ogid))
                        == self.sema.core_option_gid()
                    && let Some(&MonoArg::Type(out_ty)) = omargs.first()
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
                    } = &cparams[0].pat.kind =>
            {
                if expr_mentions_ident(receiver, name)
                    && let Some(in_ty) = self.unwrap_var_use(cbody, pname, out_ty)
                    && !self.sema.types.is_unsized(in_ty)
                    && let Ok(opt_in) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(in_ty)],
                        expr.span,
                    )
                    && let Some(t) = self.unwrap_var_use(receiver, name, opt_in)
                {
                    return Some(t);
                }
                if pname != name && expr_mentions_ident(cbody, name) {
                    return self.unwrap_var_use(cbody, name, out_ty);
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
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path, fields, base, ..
                } = __sl.as_ref();
                let sfields = match self.sema.types.get(expected).clone() {
                    TypeKind::Struct(st) => Some(st.fields.clone()),
                    TypeKind::Union(ut) => Some(ut.fields.clone()),
                    _ => None,
                };
                if let Some(sfields) = sfields {
                    for (fname, fval) in fields {
                        if is_var_path(fval, name)
                            && let Some(fi) = sfields.iter().find(|f| f.name == *fname)
                        {
                            return Some(fi.ty);
                        }
                    }
                    for (fname, fval) in fields {
                        if let Some(fi) = sfields.iter().find(|f| f.name == *fname)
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
                        if is_var_path(fval, name)
                            && let Some(fi) = v.fields.iter().find(|f| f.name == *fname)
                        {
                            return Some(fi.ty);
                        }
                    }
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
                    if segs.len() >= 2
                        && args.len() == 1
                        && segs.last().map(String::as_str) == Some("from")
                        && let Some(src_gid) = self.hint_target_gid
                        && let eff_src_gid = self.unwrap_generic_type_alias(src_gid)
                        && let Some((egid, _)) =
                            self.sema.mono_type_origin.get(&target_exp).cloned()
                        && let Some(pgid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && self.unwrap_generic_type_alias(pgid) == egid
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        let cands = self
                            .sema
                            .collect_trait_impl_candidates(from_tid, target_exp);
                        let mut unique_src: Option<TypeId> = None;
                        let mut multi = false;
                        for ti_idx in cands {
                            let imp_mod = self.sema.trait_impls[ti_idx].mod_id;
                            let block = alloc::rc::Rc::clone(&self.sema.trait_impls[ti_idx].block);
                            let Some((_, ref targs)) = block.trait_path else {
                                continue;
                            };
                            let Some(GenericArg::Type(src_te)) = targs.first() else {
                                continue;
                            };
                            let src_matches = match &src_te.kind {
                                TypeExprKind::Path { segs: ssegs, .. } => {
                                    self.sema
                                        .resolve_generic_type_path(ssegs, imp_mod)
                                        .map(|g| self.unwrap_generic_type_alias(g))
                                        == Some(eff_src_gid)
                                }
                                _ => false,
                            };
                            if !src_matches {
                                continue;
                            }
                            let Some(isub) = self.sema.match_impl_target(
                                &block.generics,
                                &block.target,
                                target_exp,
                                imp_mod,
                            ) else {
                                continue;
                            };
                            if let Some(src_ty) = self.try_resolve_under(
                                src_te,
                                imp_mod,
                                Some(target_exp),
                                Some(&isub),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            ) {
                                if unique_src.is_some_and(|u| u != src_ty) {
                                    multi = true;
                                    break;
                                }
                                unique_src = Some(src_ty);
                            }
                        }
                        if !multi
                            && let Some(src_ty) = unique_src
                            && let Some(t) = self.unwrap_var_use(&args[0], name, src_ty)
                        {
                            return Some(t);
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
                            let ret_rep = super::super::ast_util::replace_self_type_expr(
                                ret_te,
                                &imp.block.target,
                            );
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
                                let p0_rep = super::super::ast_util::replace_self_type_expr(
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
                                    {
                                        if let Some(pt) = self.try_resolve_under(
                                            pte, tpl.mod_id, None, None, &inf_t, &inf_c,
                                        ) && let Some(t) = self.unwrap_var_use(a, name, pt)
                                        {
                                            return Some(t);
                                        }
                                        // Generic conversion wrapper `fn convert<T, U: Convert<T>>(u: &U) -> T`
                                        // called as `convert(&&mut opts)` / `convert(&&mut ret)` for C FFI.
                                        let (param_ident_te, stripped_a) =
                                            match (&pte.kind, &a.kind) {
                                                (
                                                    TypeExprKind::Ref {
                                                        mutable: false,
                                                        inner: p_inner,
                                                    },
                                                    ExprKind::Unary {
                                                        op: UnaryOp::AddrOf,
                                                        expr: a_inner,
                                                    },
                                                ) => (p_inner.as_ref(), a_inner.as_ref()),
                                                _ => (pte, a),
                                            };
                                        if let TypeExprKind::Path {
                                            segs: psegs,
                                            args: pargs,
                                        } = &param_ident_te.kind
                                            && psegs.len() == 1
                                            && pargs.is_empty()
                                            && let Some(GenericParam::Type(__tp)) = tpl.decl.generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name: gn, .. } = __tp1.as_ref(); gn == &psegs[0] })
                                            }) && let TypeGenericParam {
                                                trait_bound_args, ..
                                            } = __tp.as_ref()
                                        {
                                            for (_, tb_args) in trait_bound_args {
                                                if tb_args.len() == 1
                                                    && let GenericArg::Type(t_arg_te) = &tb_args[0]
                                                    && let Some(target_ty) = self.try_resolve_under(
                                                        t_arg_te,
                                                        tpl.mod_id,
                                                        None,
                                                        None,
                                                        &inf_t,
                                                        &inf_c,
                                                    )
                                                {
                                                    if let ExprKind::Unary {
                                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                        expr: inner_v,
                                                    } = &stripped_a.kind
                                                        && let TypeKind::Ptr {
                                                            inner: pointee, ..
                                                        } = *self.sema.types.get(target_ty)
                                                        && let Some(t) =
                                                            self.unwrap_var_use(inner_v, name, pointee)
                                                    {
                                                        return Some(t);
                                                    }
                                                    if let Some(t) =
                                                        self.unwrap_var_use(stripped_a, name, target_ty)
                                                    {
                                                        return Some(t);
                                                    }
                                                }
                                            }
                                        }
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
                                        kind: ExprKind::MethodCall(__mc),
                                        ..
                                    },
                                ..
                            } if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                                && method == "push"
                                && args.len() == 1 =>
                            {
                                if let Some(t) = self.unwrap_var_use(&args[0], name, elem) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Let(__ls7)
                                if let LetStmt {
                                    pat:
                                        Pat {
                                            kind: PatKind::Ident { name: lname, .. },
                                            ..
                                        },
                                    init: Some(ie),
                                    ..
                                } = __ls7.as_ref()
                                    && lname == "__vec_val" =>
                            {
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
                                    if let StmtKind::Let(__ls) = &ist.kind
                                        && let LetStmt {
                                            pat:
                                                Pat {
                                                    kind: PatKind::Ident { name: lname, .. },
                                                    ..
                                                },
                                            init: Some(ie),
                                            ..
                                        } = __ls.as_ref()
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
                    && let ExprKind::Path { segs, args: __pa } = &tail.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    let tname = &segs[0];
                    if tname == name {
                        let shadowed = block.stmts.iter().any(|st| {
                            matches!(&st.kind, StmtKind::Let(__ls) if { let LetStmt { pat, .. } = __ls.as_ref(); pat_binds_name(pat, name) })
                        });
                        if !shadowed {
                            return Some(expected);
                        }
                    } else {
                        for (idx, st) in block.stmts.iter().enumerate().rev() {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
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
                                } = __ls.as_ref()
                                && lname == tname
                            {
                                let shadowed_before = block.stmts[..idx].iter().any(|prev| {
                                    matches!(&prev.kind, StmtKind::Let(__ls) if { let LetStmt { pat, .. } = __ls.as_ref(); pat_binds_name(pat, name) })
                                });
                                if !shadowed_before {
                                    return self.unwrap_var_use(ie, name, expected);
                                }
                                break;
                            }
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
                if let ExprKind::Tuple(ses) = &scrutinee.kind {
                    for (slot_i, se) in ses.iter().enumerate() {
                        if is_var_path(se, name) {
                            for arm in arms {
                                if let PatKind::Tuple { elems, .. } = &arm.pat.kind
                                    && let Some(PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    }) = elems.get(slot_i).map(|p| &p.kind)
                                    && !matches!(bname.as_str(), "None" | "Some" | "Ok" | "Err")
                                    && self
                                        .sema
                                        .resolve_enum_variant_path(
                                            core::slice::from_ref(bname),
                                            self.mod_id,
                                            self.self_ty,
                                        )
                                        .is_none()
                                    && let Some(t) = self.unwrap_var_use(&arm.body, bname, expected)
                                {
                                    return Some(t);
                                }
                            }
                        }
                    }
                }
                if is_var_path(scrutinee, name) {
                    let mut some_ty: Option<TypeId> = None;
                    let mut ok_ty: Option<TypeId> = None;
                    let mut err_ty: Option<TypeId> = None;
                    let mut some_ok_ty: Option<TypeId> = None;
                    let mut some_err_ty: Option<TypeId> = None;
                    for arm in arms {
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                            && elems.len() == 1
                        {
                            let vname = path.last().map(String::as_str);
                            if let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            {
                                if vname == Some("Some") && some_ty.is_none() {
                                    some_ty = self.unwrap_var_use(&arm.body, bname, expected);
                                } else if vname == Some("Ok") && ok_ty.is_none() {
                                    ok_ty = self.unwrap_var_use(&arm.body, bname, expected);
                                } else if vname == Some("Err") && err_ty.is_none() {
                                    err_ty = self
                                        .unwrap_var_use(&arm.body, bname, expected)
                                        .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                                }
                            } else if vname == Some("Ok")
                                && ok_ty.is_none()
                                && let PatKind::TupleStruct(__ts) = &elems[0].kind
                                && let TupleStructPat {
                                    path: ipath,
                                    elems: ielems,
                                    ..
                                } = __ts.as_ref()
                                && ielems.len() == 1
                                && ipath.last().map(String::as_str) == Some("Some")
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &ielems[0].kind
                                && let Some(inner_ok) =
                                    self.unwrap_var_use(&arm.body, bname, expected)
                                && !self.sema.types.is_unsized(inner_ok)
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Ok(opt_ok) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_ok)],
                                    scrutinee.span,
                                )
                            {
                                ok_ty = Some(opt_ok);
                            } else if vname == Some("Some")
                                && let PatKind::TupleStruct(__ts) = &elems[0].kind
                                && let TupleStructPat {
                                    path: ipath,
                                    elems: ielems,
                                    ..
                                } = __ts.as_ref()
                                && ielems.len() == 1
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &ielems[0].kind
                            {
                                let ivname = ipath.last().map(String::as_str);
                                if ivname == Some("Ok") && some_ok_ty.is_none() {
                                    some_ok_ty = self.unwrap_var_use(&arm.body, bname, expected);
                                } else if ivname == Some("Err") && some_err_ty.is_none() {
                                    some_err_ty = self
                                        .unwrap_var_use(&arm.body, bname, expected)
                                        .or_else(|| self.scan_expr_for_var_hint(bname, &arm.body));
                                }
                            }
                        }
                    }
                    if let (Some(ot), Some(et)) = (some_ok_ty, some_err_ty)
                        && !self.sema.types.is_unsized(ot)
                        && !self.sema.types.is_unsized(et)
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ot), MonoArg::Type(et)],
                            scrutinee.span,
                        )
                        && let Ok(oot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(rt)],
                            scrutinee.span,
                        )
                    {
                        return Some(oot);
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
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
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
                                    GenericParam::Type(__tp) => {
                                        let TypeGenericParam { name: gname, .. } = __tp.as_ref();
                                        if let Some(&ty) = inf_t.get(gname) {
                                            margs.push(MonoArg::Type(ty));
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    GenericParam::Const(__cp) => {
                                        let ConstGenericParam { name: gname, .. } = __cp.as_ref();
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
                if let Some(t) = then_blk
                    .tail
                    .as_deref()
                    .and_then(|t| self.unwrap_var_use(t, name, expected))
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|ee| self.unwrap_var_use(ee, name, expected))
                    })
                {
                    return Some(t);
                }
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
                        && let PatKind::TupleStruct(__ts) = &pat.kind
                        && let TupleStructPat { path, elems, .. } = __ts.as_ref()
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
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                if is_var_path(scrutinee, name)
                    && let PatKind::TupleStruct(__ts) = &pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let PatKind::Ident {
                        name: bname,
                        by_ref,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    self.ctor_hint_depth += 1;
                    let inner_res = self.scan_stmts_for_var_hint(
                        bname,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        Some(expected),
                    );
                    self.ctor_hint_depth -= 1;
                    if let Some(mut inner_ty) = inner_res {
                        if *by_ref {
                            inner_ty = self.sema.types.deref_inner(inner_ty).unwrap_or(inner_ty);
                        }
                        if !self.sema.types.is_unsized(inner_ty)
                            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(inner_ty)],
                                expr.span,
                            )
                        {
                            return Some(opt_ty);
                        }
                    }
                }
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
}
