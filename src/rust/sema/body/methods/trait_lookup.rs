//! Trait-method signature lookup, trait-bound inference, and parser/invariants hint helpers.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn infer_int_ty_for_method(&mut self, method: &str) -> Option<TypeId> {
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

    pub(in super::super) fn unique_int_for_param_bounds(
        &mut self,
        pname: &str,
        generics: &[GenericParam],
        tpl_mod: usize,
    ) -> Option<TypeId> {
        self.unique_int_for_param_bounds_with_where(pname, generics, &[], tpl_mod)
    }

    pub(in super::super) fn unique_int_for_param_bounds_with_where(
        &mut self,
        pname: &str,
        generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        tpl_mod: usize,
    ) -> Option<TypeId> {
        let mut bounds: Vec<Vec<String>> = generics
            .iter()
            .find_map(|g| match g {
                GenericParam::Type(__tp)
                    if let TypeGenericParam {
                        name, trait_bounds, ..
                    } = __tp.as_ref()
                        && name == pname =>
                {
                    Some(trait_bounds.clone())
                }
                _ => None,
            })
            .unwrap_or_default();
        for (lhs, bp, bargs) in where_trait_bounds {
            if bargs.is_empty()
                && matches!(
                    &lhs.kind,
                    TypeExprKind::Path { segs, args }
                        if segs.len() == 1 && args.is_empty() && segs[0] == pname
                )
            {
                bounds.push(bp.clone());
            }
        }
        if bounds.is_empty() {
            return None;
        }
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
        found
    }

    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn infer_untyped_int_from_trait_bound(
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
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref()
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
        // Hint untyped range endpoints from `Range<O>` where `O: CustomTrait` (e.g. `O: ToOffset`).
        if let ExprKind::Range {
            start,
            end,
            inclusive,
        } = &arg.kind
            && (start.as_deref().is_some_and(is_untyped_int_expr)
                || end.as_deref().is_some_and(is_untyped_int_expr))
            && let TypeExprKind::Path { segs, args } = &pte.kind
            && let Some(rn) = segs.last().map(String::as_str)
            && rn
                == match (start.is_some(), end.is_some(), *inclusive) {
                    (true, true, false) => "Range",
                    (true, true, true) => "RangeInclusive",
                    (true, false, false) => "RangeFrom",
                    (false, true, false) => "RangeTo",
                    (false, true, true) => "RangeToInclusive",
                    _ => "",
                }
            && args.len() == 1
            && let GenericArg::Type(TypeExpr {
                kind:
                    TypeExprKind::Path {
                        segs: psegs,
                        args: pargs,
                    },
                ..
            }) = &args[0]
            && psegs.len() == 1
            && pargs.is_empty()
            && let Some(elem_t) = self.unique_int_for_param_bounds(&psegs[0], generics, tpl_mod)
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rn)
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(elem_t)], arg.span)
        {
            return Some(rty);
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
            && let ExprKind::MethodCall(__mc) = &inner_arg.kind
            && let MethodCallExpr {
                receiver: slice_recv,
                method: slice_m,
                args: slice_args,
                ty_args: slice_targs,
                ..
            } = __mc.as_ref()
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
                        .is_some_and(|t| super::super::is_var_path(t, "__vec_buf"))
                    {
                        fn block_has_untyped_vec_val(stmts: &[Stmt]) -> bool {
                            stmts.iter().any(|st| match &st.kind {
                                StmtKind::Let(__ls)
                                    if let LetStmt {
                                        pat:
                                            Pat {
                                                kind: PatKind::Ident { name, .. },
                                                ..
                                            },
                                        ty: None,
                                        init: Some(ie),
                                        ..
                                    } = __ls.as_ref() =>
                                {
                                    name == "__vec_val" && is_untyped_int_expr(ie)
                                }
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
                        super::super::is_var_path(t, "__vec_lit")
                            || super::super::is_var_path(t, "__v")
                    }) {
                        block.stmts.iter().all(|st| match &st.kind {
                            StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind: ExprKind::MethodCall(__mc),
                                        ..
                                    },
                                ..
                            } if let MethodCallExpr {
                                method,
                                args: pargs,
                                ..
                            } = __mc.as_ref()
                                && method == "push"
                                && pargs.len() == 1 =>
                            {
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
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name, trait_bounds, ..
                        } = __tp.as_ref()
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
        // Tuple argument containing an untyped int literal passed to a bare generic
        // param `T: Trait` (e.g. `tokio::net::lookup_host((domain.as_str(), 0))` where
        // `(&str, u16): ToSocketAddrsPriv`).
        if let ExprKind::Tuple(tup_es) = &inner_arg.kind
            && tup_es.len() >= 2
            && tup_es.iter().any(is_untyped_int_expr)
            && let TypeExprKind::Path { segs, args } = &inner_pte.kind
            && segs.len() == 1
            && args.is_empty()
        {
            let pname = &segs[0];
            let mut bound_paths: Vec<&[String]> = Vec::new();
            for gp in generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name, trait_bounds, ..
                    } = __tp.as_ref()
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
            let elem_tys: Vec<Option<TypeId>> = tup_es
                .iter()
                .map(|e| {
                    (!is_untyped_int_expr(e))
                        .then(|| self.quick_infer_expr_ty(e))
                        .flatten()
                })
                .collect();
            self.sema.sync_trait_impl_index();
            for tp in bound_paths {
                let Some(btid) = self.sema.resolve_trait_path(tp, tpl_mod) else {
                    continue;
                };
                let idxs = self
                    .sema
                    .trait_impls_by_trait
                    .get(&btid)
                    .cloned()
                    .unwrap_or_default();
                let mut matched_tup: Option<TypeId> = None;
                let mut ambiguous = false;
                for idx in idxs {
                    let (imp_mod, imp_gens, imp_target) = {
                        let ti = &self.sema.trait_impls[idx];
                        (
                            ti.mod_id,
                            ti.block.generics.clone(),
                            ti.block.target.clone(),
                        )
                    };
                    let TypeExprKind::Tuple(t_tes) = &imp_target.kind else {
                        continue;
                    };
                    if t_tes.len() != tup_es.len() {
                        continue;
                    }
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let mut ok = true;
                    for (te, et_opt) in t_tes.iter().zip(elem_tys.iter()) {
                        if let Some(et) = *et_opt {
                            self.sema.unify_type_expr(
                                te, et, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                    let mut resolved_elems = Vec::with_capacity(t_tes.len());
                    for (i, (te, et_opt)) in t_tes.iter().zip(elem_tys.iter()).enumerate() {
                        let Some(rt) =
                            self.try_resolve_under(te, imp_mod, None, None, &inf_t, &inf_c)
                        else {
                            ok = false;
                            break;
                        };
                        if let Some(et) = *et_opt {
                            let et_d = self.sema.types.deref_inner(et);
                            let rt_d = self.sema.types.deref_inner(rt);
                            if rt != et && rt_d != Some(et) && et_d != Some(rt) {
                                ok = false;
                                break;
                            }
                        } else if is_untyped_int_expr(&tup_es[i]) && !self.sema.types.is_int(rt) {
                            ok = false;
                            break;
                        }
                        resolved_elems.push(rt);
                    }
                    if ok {
                        let cand = self.sema.types.intern_tuple(resolved_elems);
                        if matched_tup.is_some_and(|prev| prev != cand) {
                            ambiguous = true;
                            break;
                        }
                        matched_tup = Some(cand);
                    }
                }
                if !ambiguous && let Some(cand) = matched_tup {
                    let res = if is_ref {
                        self.sema.types.intern_ref(is_mut, cand)
                    } else {
                        cand
                    };
                    return Some(res);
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
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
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
            inner_ty = self.unique_int_for_param_bounds(pname, generics, tpl_mod);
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

    pub(in super::super) fn reverse_infer_assoc_ty_target(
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
                ItemKind::TypeAlias(__ta)
                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                        && name == assoc_name =>
                {
                    Some(ty)
                }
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
                ItemKind::TypeAlias(__ta)
                    if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                        && name == assoc_name =>
                {
                    Some(ty)
                }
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
                                .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
                        {
                            pairs.push((segs[0].clone(), conc));
                            return true;
                        }
                        if segs.len() == 1
                            && args.is_empty()
                            && generics
                                .iter()
                                .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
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
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    inf_t.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    inf_c.contains_key(name)
                }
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

    pub(in super::super) fn propagate_trait_bound_args(
        &mut self,
        generics: &[GenericParam],
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
    ) {
        for _pass in 0..4 {
            let pass_before = inf_types.len() + inf_consts.len();
            for gp in generics {
                let GenericParam::Type(__tp) = gp else {
                    continue;
                };
                let TypeGenericParam {
                    name,
                    trait_bound_args,
                    assoc_bounds,
                    ..
                } = __tp.as_ref();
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
                            && let Some(GenericParam::Type(__tp)) = generics.iter().find(|g| {
                                matches!(g, GenericParam::Type(__tp1) if { let TypeGenericParam { name: gn, .. } = __tp1.as_ref(); gn == &segs[0] })
                            }) && let TypeGenericParam {
                                trait_bounds: tbounds,
                                ..
                            } = __tp.as_ref()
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
                    if bpath.last().map(String::as_str) == Some("From")
                        && bargs.len() == 1
                        && let GenericArg::Type(bte) = &bargs[0]
                    {
                        self.sema.unify_type_expr(
                            bte, bound_ty, generics, inf_types, inf_consts, tpl_mod, None,
                        );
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
                        let tr_has_default_param = self.sema.traits[tid.0 as usize]
                            .decl
                            .generics
                            .first()
                            .is_some_and(|gp| {
                                matches!(gp, GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam { default: Some(_), .. }))
                            });
                        let mut uniq_hargs: Option<Vec<TypeId>> = None;
                        let mut ambig_hargs = false;
                        for (htid, hargs) in &thints {
                            if *htid != tid {
                                continue;
                            }
                            let eff_hargs: Vec<TypeId> =
                                if hargs.is_empty() && bargs.len() == 1 && tr_has_default_param {
                                    vec![bound_ty]
                                } else if hargs.len() == bargs.len() {
                                    hargs.clone()
                                } else {
                                    continue;
                                };
                            let compat = bargs.iter().zip(eff_hargs.iter()).all(|(ga, &ht)| {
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
                                if let Some(ref prev) = uniq_hargs {
                                    if *prev != eff_hargs {
                                        ambig_hargs = true;
                                        break;
                                    }
                                } else {
                                    uniq_hargs = Some(eff_hargs);
                                }
                            }
                        }
                        if !ambig_hargs && let Some(hargs) = uniq_hargs {
                            for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                                if let GenericArg::Type(te) = ga {
                                    self.sema.unify_type_expr(
                                        te, ht, generics, inf_types, inf_consts, tpl_mod, None,
                                    );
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
                    let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                    let tr_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                    'cand: for cand_ty in cand_tys {
                        let t_impls = self.sema.collect_trait_impl_candidates(tid, cand_ty);
                        let mut merged_args: Option<Vec<Option<TypeId>>> = None;
                        for &idx in &t_impls {
                            let imp_ref = &self.sema.trait_impls[idx];
                            let Some((_, ref imp_targs)) = imp_ref.block.trait_path else {
                                continue;
                            };
                            if imp_targs.len() > tr_gens.len() || bargs.len() > tr_gens.len() {
                                continue;
                            }
                            if imp_targs.len() < bargs.len()
                                && !(imp_targs.len()..bargs.len()).all(|k| {
                                    matches!(
                                        tr_gens.get(k),
                                        Some(GenericParam::Type(__tp)) if matches!(__tp.as_ref(), TypeGenericParam {
                                            default: Some(_),
                                            ..
                                        }))
                                })
                            {
                                continue;
                            }
                            if imp_targs.len() > bargs.len()
                                && !(bargs.len()..imp_targs.len()).all(|k| {
                                    matches!(
                                        tr_gens.get(k),
                                        Some(GenericParam::Type(__tp)) if matches!(__tp.as_ref(), TypeGenericParam {
                                            default: Some(_),
                                            ..
                                        }))
                                })
                            {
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
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam {
                                        name: gname,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                    && let Some(&gty) = subst.types.get(gname)
                                {
                                    let fn_inner = self.sema.peel_fn_wrappers(gty);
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
                                    if let GenericParam::Type(__tp) = gp
                                        && let TypeGenericParam {
                                            name: gname,
                                            trait_bounds,
                                            ..
                                        } = __tp.as_ref()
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
                                            matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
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
                            let mut resolved_imp_args = Vec::with_capacity(bargs.len());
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
                            if resolved_imp_args.len() < bargs.len() {
                                let mut tr_sub = SubstEnv::default();
                                for (k, gp) in tr_gens.iter().enumerate() {
                                    if let (GenericParam::Type(__tp), Some(Some(rt))) =
                                        (gp, resolved_imp_args.get(k))
                                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                                    {
                                        tr_sub.types.insert(name.clone(), *rt);
                                    }
                                }
                                for k in resolved_imp_args.len()..bargs.len() {
                                    let def_res = if let Some(GenericParam::Type(__tp)) =
                                        tr_gens.get(k)
                                        && let TypeGenericParam {
                                            name,
                                            default: Some(def_te),
                                            ..
                                        } = __tp.as_ref()
                                    {
                                        self.sema.push_subst(tr_sub.clone());
                                        let r = self
                                            .sema
                                            .resolve_type(def_te, tr_mod, Some(cand_ty))
                                            .ok();
                                        self.sema.pop_subst();
                                        if let Some(rt) = r {
                                            tr_sub.types.insert(name.clone(), rt);
                                        }
                                        r
                                    } else {
                                        None
                                    };
                                    resolved_imp_args.push(def_res);
                                }
                            }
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
                                match merged_args {
                                    None => {
                                        merged_args = Some(resolved_imp_args);
                                    }
                                    Some(ref mut acc) => {
                                        for (a, c) in acc.iter_mut().zip(resolved_imp_args.iter()) {
                                            if *a != *c {
                                                *a = None;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(agreed) = merged_args {
                            let before_u = inf_types.len() + inf_consts.len();
                            for (ba, ria) in bargs.iter().zip(agreed.iter()) {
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
            if inf_types.len() + inf_consts.len() == pass_before {
                break;
            }
        }
    }

    pub(in super::super) fn find_trait_method_by_sig(
        &mut self,
        self_ty: TypeId,
        method: &str,
        ty_args_len: usize,
        args: &[Expr],
        expected: Option<TypeId>,
        want_ref_opt: Option<bool>,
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
                        ItemKind::TypeAlias(__ta)
                            if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                && name == &segs[1] =>
                        {
                            Some(ty)
                        }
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
                    ExprKind::StructLit(__sl) => {
                        let StructLitExpr { path, .. } = __sl.as_ref();
                        self.sema
                            .resolve_generic_type_path(path, self.mod_id)
                            .or_else(|| {
                                self.sema
                                    .resolve_generic_enum_variant_path(path, self.mod_id)
                                    .map(|(g, _)| g)
                            })
                            .map(|g| self.unwrap_generic_type_alias(g))
                    }
                    _ => None,
                }
            })
            .collect();
        if arg_tys.iter().all(Option::is_none)
            && arg_gids.iter().all(Option::is_none)
            && expected.is_none()
            && ty_args_len == 0
            && concrete_idxs.len() <= 1
            && self.expected_iter_elem_trait_bound.is_none()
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
        let in_scope_tids = self.traits_in_scope_for_method(method);
        if in_scope_tids.is_empty() {
            return None;
        }
        let all_idxs: Vec<usize> = concrete_idxs
            .into_iter()
            .chain(b0_idxs)
            .chain(generic_idxs)
            .chain(blanket_idxs)
            .collect();
        let multi_cand = all_idxs.len() > 1;
        for &idx in &all_idxs {
            let imp_ref = &self.sema.trait_impls[idx];
            if imp_ref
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
            let is_default = !imp
                .block
                .items
                .iter()
                .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method));
            let Some(FnParam::SelfParam { is_ref, .. }) = fdecl.params.first() else {
                continue;
            };
            if let Some(wr) = want_ref_opt
                && *is_ref != wr
            {
                continue;
            }
            if fdecl.params.len() != args.len() + 1 || fdecl.generics.len() < ty_args_len {
                continue;
            }
            let mut all_gens = imp.block.generics.clone();
            for gp in &fdecl.generics {
                let gname = match gp {
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        name
                    }
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        name
                    }
                };
                if !all_gens.iter().any(|eg| match eg {
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        name == gname
                    }
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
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
            if let Some((req_tid, ref req_args)) = self.expected_iter_elem_trait_bound.clone() {
                for gp in &imp.block.generics {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            trait_bound_args, ..
                        } = __tp.as_ref()
                    {
                        for (bp, bargs) in trait_bound_args {
                            if self.sema.resolve_trait_path(bp, imp.mod_id) == Some(req_tid) {
                                for (ga, req_opt) in bargs.iter().zip(req_args.iter()) {
                                    if let (GenericArg::Type(te), Some(rt)) = (ga, *req_opt) {
                                        self.sema.unify_type_expr(
                                            te,
                                            rt,
                                            &all_gens,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp.mod_id,
                                            Some(self_ty),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                for (_, w_bp, w_bargs) in &imp.block.where_trait_bounds {
                    if self.sema.resolve_trait_path(w_bp, imp.mod_id) == Some(req_tid) {
                        for (ga, req_opt) in w_bargs.iter().zip(req_args.iter()) {
                            if let (GenericArg::Type(te), Some(rt)) = (ga, *req_opt) {
                                self.sema.unify_type_expr(
                                    te,
                                    rt,
                                    &all_gens,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    Some(self_ty),
                                );
                            }
                        }
                    }
                }
                self.propagate_trait_bound_args(
                    &all_gens,
                    &mut inf_types,
                    &mut inf_consts,
                    imp.mod_id,
                );
                if !imp.block.where_assoc_bounds.is_empty()
                    || !imp.block.where_trait_bounds.is_empty()
                {
                    self.propagate_where_bounds(
                        &imp.block.where_assoc_bounds,
                        &imp.block.where_trait_bounds,
                        &all_gens,
                        imp.mod_id,
                        Some(self_ty),
                        None,
                        &mut inf_types,
                        &mut inf_consts,
                        true,
                    );
                }
            }
            if is_default && let Some((_, ref imp_targs)) = imp.block.trait_path {
                let tr_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                let tr_mod = self.sema.traits[tid.0 as usize].mod_id;
                for (k, tr_gp) in tr_gens.iter().enumerate() {
                    match tr_gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, default, .. } = __tp.as_ref();
                            let resolved_t = if let Some(GenericArg::Type(ate)) = imp_targs.get(k) {
                                self.try_resolve_under(
                                    ate,
                                    imp.mod_id,
                                    Some(self_ty),
                                    None,
                                    &inf_types,
                                    &inf_consts,
                                )
                            } else if let Some(dte) = default {
                                self.try_resolve_under(
                                    dte,
                                    tr_mod,
                                    Some(self_ty),
                                    None,
                                    &inf_types,
                                    &inf_consts,
                                )
                            } else {
                                None
                            };
                            if let Some(rt) = resolved_t {
                                inf_types.insert(name.clone(), rt);
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            if let Some(GenericArg::Const(ce)) = imp_targs.get(k)
                                && let Ok((cv, cty)) = self.sema.eval_const_expr(
                                    ce,
                                    Some(TY_USIZE),
                                    imp.mod_id,
                                    Some(self_ty),
                                )
                                && let Some(v) = cv.as_i128()
                            {
                                inf_consts.insert(name.clone(), (v, cty));
                            }
                        }
                    }
                }
            }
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
            if fdecl.ret.is_none() && expected.is_some_and(|exp| exp != TY_UNIT && exp != TY_NEVER)
            {
                continue;
            }
            let mut deferred_res_err: Option<(TypeExpr, TypeId, usize)> = None;
            if let (Some(ret_te), Some(exp)) = (&fdecl.ret, expected) {
                let eff_ret_mod = if has_self_assoc(ret_te) {
                    imp.mod_id
                } else {
                    fn_mod
                };
                let eff_ret = if has_self_assoc(ret_te) {
                    expand_self_assoc(ret_te, &imp, 0)
                } else {
                    ret_te.clone()
                };
                let (umod, exp_rt) = self.expand_type_alias_for_unify(eff_ret_mod, eff_ret);
                let has_assoc_bounds = all_gens.iter().any(|gp| {
                        matches!(
                            gp,
                            GenericParam::Type(__tp) if { let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref(); !assoc_bounds.is_empty() })
                    });
                if has_assoc_bounds
                    && let TypeExprKind::Path { segs, args: rargs } = &exp_rt.kind
                    && rargs.len() == 2
                    && let (GenericArg::Type(ok_te), GenericArg::Type(err_te)) =
                        (&rargs[0], &rargs[1])
                    && self
                        .sema
                        .resolve_generic_type_path(segs, umod)
                        .map(|g| self.unwrap_generic_type_alias(g))
                        == self.sema.core_result_gid()
                    && let TypeKind::Enum(et) = self.sema.types.get(exp).clone()
                    && let Some(ok_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ok" && v.fields.len() == 1)
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_v.fields[0].ty,
                        &all_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        Some(self_ty),
                    );
                    if let Some(err_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                    {
                        let err_from_fn_assoc = ty_args_len > 0
                            && matches!(
                                &err_te.kind,
                                TypeExprKind::Path { segs: es, args: ea }
                                    if es.len() == 1
                                        && ea.is_empty()
                                        && fdecl.generics.iter().any(|gp| {
                                            matches!(
                                                gp,
                                                GenericParam::Type(__tp)
                                                    if { let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref(); assoc_bounds.iter().any(|(_, _, ate)| {
                                                        super::super::ast_util::type_expr_mentions_ident(ate, &es[0])
                                                    }) })
                                        })
                            );
                        if !err_from_fn_assoc {
                            deferred_res_err = Some((err_te.clone(), err_v.fields[0].ty, umod));
                        }
                    }
                } else {
                    self.sema.unify_type_expr(
                        &exp_rt,
                        exp,
                        &all_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        umod,
                        Some(self_ty),
                    );
                }
            }
            self.propagate_trait_bound_args(&all_gens, &mut inf_types, &mut inf_consts, fn_mod);
            if let Some((err_te, err_ty, umod)) = deferred_res_err {
                self.sema.unify_type_expr(
                    &err_te,
                    err_ty,
                    &all_gens,
                    &mut inf_types,
                    &mut inf_consts,
                    umod,
                    Some(self_ty),
                );
            }
            let mut params_match = true;
            let mut matched_by_arg_gid = false;
            for (((p, aty_opt), agid_opt), arg_expr) in fdecl
                .params
                .iter()
                .skip(1)
                .zip(arg_tys.iter())
                .zip(arg_gids.iter())
                .zip(args.iter())
            {
                if let (FnParam::Typed { ty: pte, .. }, ExprKind::Tuple(es)) = (p, &arg_expr.kind)
                    && !es.is_empty()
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
                    if let Some(rpty) = self.try_resolve_under(
                        &pte_eff,
                        p_mod,
                        Some(self_ty),
                        None,
                        &inf_types,
                        &inf_consts,
                    ) {
                        let tup_ok = match self.sema.types.get(rpty).clone() {
                            TypeKind::Tuple(ts) if ts.elems.len() == es.len() => {
                                es.iter().zip(ts.elems.iter()).all(|(ae, &et)| {
                                    if is_untyped_int_expr(ae) {
                                        self.sema.types.is_int(et)
                                    } else if super::super::ast_util::is_untyped_float_expr(ae) {
                                        self.sema.types.is_float(et)
                                    } else if let Some(aet) = self.quick_infer_expr_ty(ae) {
                                        aet == et
                                    } else {
                                        true
                                    }
                                })
                            }
                            _ => false,
                        };
                        if !tup_ok {
                            params_match = false;
                            break;
                        }
                        matched_by_arg_gid = true;
                        continue;
                    }
                }
                if let FnParam::Typed { ty: pte, .. } = p
                    && aty_opt.is_none()
                    && (is_untyped_int_expr(arg_expr)
                        || super::super::ast_util::is_untyped_float_expr(arg_expr))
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
                    if let Some(rpty) = self.try_resolve_under(
                        &pte_eff,
                        p_mod,
                        Some(self_ty),
                        None,
                        &inf_types,
                        &inf_consts,
                    ) {
                        let num_ok = if is_untyped_int_expr(arg_expr) {
                            self.sema.types.is_int(rpty)
                        } else {
                            self.sema.types.is_float(rpty)
                        };
                        if !num_ok {
                            params_match = false;
                            break;
                        }
                        matched_by_arg_gid = true;
                        continue;
                    }
                }
                if let (FnParam::Typed { ty: pte, .. }, None, Some(agid)) = (p, *aty_opt, *agid_opt)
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
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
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
                        let ref_compat = match (self.sema.types.get(rpty), self.sema.types.get(aty))
                        {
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
        None
    }

    pub(in super::super) fn find_ref_aware_trait_method(
        &mut self,
        self_ty: TypeId,
        method: &str,
        arg_ty: TypeId,
        require_self_param: bool,
        want_ref_opt: Option<bool>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        let in_scope_opt = require_self_param.then(|| self.traits_in_scope_for_method(method));
        let lookup = |this: &mut Self, ty: TypeId| {
            let cand = if let Some(ref in_scope) = in_scope_opt {
                this.find_in_scope_trait_method_ex(
                    self_ty,
                    method,
                    in_scope,
                    &[ty],
                    true,
                    want_ref_opt,
                )
            } else if require_self_param {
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

    pub(in super::super) fn call_iterator_trait_method(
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
            // A by-value receiver behind a reference would move out of the borrow.
            let through_ref = target != hrecv.ty;
            if let Some(&fid) =
                self.sema
                    .local_trait_impl_methods
                    .get(&(target, trait_id, String::from(method)))
            {
                let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                if let Some((want_ref, want_mut)) = sig.self_param
                    && sig.params.len() == 1
                    && (want_ref || !through_ref)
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
                && matches!(
                    fdecl.params.first(),
                    Some(FnParam::SelfParam { is_ref, .. }) if *is_ref || !through_ref
                )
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
    pub(in super::super) fn infer_invariants_ptr_hint(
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
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                {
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
}
