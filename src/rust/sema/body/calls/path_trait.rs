//! UFCS trait method calls (`Trait::method(...)`) and argument-driven associated trait lookup.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn try_check_ufcs_trait_call(
        &mut self,
        segs: &[String],
        parent_ty_args: &[GenericArg],
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        // UFCS trait method call: `core::fmt::Display::fmt(self, f)`, `Default::default()`,
        // or turbofished trait call `Into::<T>::into(self)`.
        if segs.len() >= 2
            && let Some(trait_id) = self
                .sema
                .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let explicit_trait_args: Vec<TypeId> = parent_ty_args
                .iter()
                .filter_map(|ga| match ga {
                    GenericArg::Type(te) if !type_expr_has_infer(te) => {
                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                    }
                    _ => None,
                })
                .collect();
            let fn_name = segs.last().unwrap();
            if args.len() == 1
                && ((fn_name == "try_into"
                    && Some(trait_id) == self.sema.core_trait_id("convert", "TryInto"))
                    || (fn_name == "into"
                        && Some(trait_id) == self.sema.core_trait_id("convert", "Into")))
            {
                if !parent_ty_args.is_empty() && explicit_trait_args.len() == 1 {
                    let target_ty = explicit_trait_args[0];
                    if fn_name == "try_into" {
                        let saved_try_ok = self.try_ok_hint;
                        self.try_ok_hint = Some(target_ty);
                        let res =
                            self.check_method_call(&args[0], fn_name, ty_args, &[], expected, span);
                        self.try_ok_hint = saved_try_ok;
                        return res.map(Some);
                    }
                    return self
                        .check_method_call(&args[0], fn_name, ty_args, &[], Some(target_ty), span)
                        .map(Some);
                }
                let eff_mta = if !parent_ty_args.is_empty() {
                    parent_ty_args
                } else {
                    ty_args
                };
                return self
                    .check_method_call(&args[0], fn_name, eff_mta, &[], expected, span)
                    .map(Some);
            }
            let (trait_id, trait_decl, trait_mod, tmethod) = {
                let mut found = None;
                let mut queue = alloc::collections::VecDeque::new();
                let mut visited = alloc::collections::BTreeSet::new();
                queue.push_back(trait_id);
                while let Some(cur_tid) = queue.pop_front() {
                    if !visited.insert(cur_tid) {
                        continue;
                    }
                    let cur_decl = self.sema.traits[cur_tid.0 as usize].decl.clone();
                    let cur_mod = self.sema.traits[cur_tid.0 as usize].mod_id;
                    if let Some(fm) = cur_decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == *fn_name => Some(f.clone()),
                        _ => None,
                    }) {
                        found = Some((cur_tid, cur_decl, cur_mod, Some(fm)));
                        break;
                    }
                    for st_path in &cur_decl.supertraits {
                        if let Some(stid) = self.sema.resolve_trait_path(st_path, cur_mod) {
                            queue.push_back(stid);
                        }
                    }
                }
                found.unwrap_or_else(|| {
                    (
                        trait_id,
                        self.sema.traits[trait_id.0 as usize].decl.clone(),
                        self.sema.traits[trait_id.0 as usize].mod_id,
                        None,
                    )
                })
            };
            let method_first_param = tmethod.as_ref().and_then(|f| f.params.first().cloned());
            let takes_ref_self = matches!(
                method_first_param,
                Some(FnParam::SelfParam { is_ref: true, .. })
            );
            let takes_no_self = !matches!(method_first_param, Some(FnParam::SelfParam { .. }));
            let mut candidate_tys: Vec<TypeId> = Vec::new();
            let mut checked_h0_ty: Option<TypeId> = None;
            if takes_no_self {
                let solved_hint = self
                    .solved_hint(self.current_expr_key)
                    .filter(|h| h.span == span)
                    .cloned();
                if let Some(ref h) = solved_hint
                    && let Some(&self_t) = h.generic_types.get("Self")
                {
                    candidate_tys.push(self_t);
                }
                let eff_expected = expected.or_else(|| solved_hint.and_then(|h| h.expected_ty));
                let ret_is_bare_self = tmethod.as_ref().is_none_or(|f| {
                    f.ret.as_ref().is_some_and(|rt| {
                        matches!(
                            &rt.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                        )
                    })
                });
                if let Some(exp) = eff_expected {
                    if ret_is_bare_self {
                        candidate_tys.push(exp);
                    }
                    if let Some(d_exp) = self.sema.types.deref_inner(exp)
                        && d_exp != exp
                        && !candidate_tys.contains(&d_exp)
                    {
                        candidate_tys.push(d_exp);
                    }
                    if let TypeKind::Enum(et) = self.sema.types.get(exp).clone() {
                        for v in &et.variants {
                            if matches!(v.name.as_str(), "Ok" | "Some" | "Err")
                                && v.fields.len() == 1
                            {
                                let ft = v.fields[0].ty;
                                if !ret_is_bare_self
                                    && let TypeKind::Tuple(tt) = self.sema.types.get(ft)
                                    && let Some(&e0) = tt.elems.first()
                                    && !candidate_tys.contains(&e0)
                                {
                                    candidate_tys.push(e0);
                                }
                                if !candidate_tys.contains(&ft) {
                                    candidate_tys.push(ft);
                                }
                                if let TypeKind::Tuple(tt) = self.sema.types.get(ft)
                                    && let Some(&e0) = tt.elems.first()
                                    && !candidate_tys.contains(&e0)
                                {
                                    candidate_tys.push(e0);
                                }
                            }
                        }
                    }
                    if let TypeKind::Tuple(tt) = self.sema.types.get(exp)
                        && let Some(&e0) = tt.elems.first()
                        && !candidate_tys.contains(&e0)
                    {
                        candidate_tys.push(e0);
                    }
                    if !ret_is_bare_self && !candidate_tys.contains(&exp) {
                        candidate_tys.push(exp);
                    }
                }
                if let Some(tok) = self.try_ok_hint {
                    if ret_is_bare_self && !candidate_tys.contains(&tok) {
                        candidate_tys.push(tok);
                    }
                    if let TypeKind::Tuple(tt) = self.sema.types.get(tok)
                        && let Some(&e0) = tt.elems.first()
                        && !candidate_tys.contains(&e0)
                    {
                        candidate_tys.push(e0);
                    }
                    if !ret_is_bare_self && !candidate_tys.contains(&tok) {
                        candidate_tys.push(tok);
                    }
                }
                if let Some(te) = self.try_err_hint
                    && !candidate_tys.contains(&te)
                {
                    candidate_tys.push(te);
                }
                if !self.is_inferring_ret && self.ret_ty != TY_UNIT {
                    if let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty).clone() {
                        for v in &et.variants {
                            if matches!(v.name.as_str(), "Err" | "Ok" | "Some")
                                && v.fields.len() == 1
                                && !candidate_tys.contains(&v.fields[0].ty)
                            {
                                candidate_tys.push(v.fields[0].ty);
                            }
                        }
                    }
                    if !candidate_tys.contains(&self.ret_ty) {
                        candidate_tys.push(self.ret_ty);
                    }
                }
                if candidate_tys.is_empty() && args.is_empty() {
                    self.sema.sync_trait_impl_index();
                    let mut uniq_impl: Option<TypeId> = None;
                    let mut multi = false;
                    if let Some(idxs) = self.sema.trait_impls_by_trait.get(&trait_id) {
                        for &idx in idxs {
                            let imp = &self.sema.trait_impls[idx];
                            if let Some(rt) = imp.resolved_target {
                                if uniq_impl.is_some_and(|u| u != rt) {
                                    multi = true;
                                    break;
                                }
                                uniq_impl = Some(rt);
                            } else {
                                multi = true;
                                break;
                            }
                        }
                    }
                    if !multi && let Some(rt) = uniq_impl {
                        candidate_tys.push(rt);
                    }
                }
            }
            let first_arg_hint = match self.pending_arg0_hint.take() {
                Some(super::super::PendingArgHint::Type(t)) => Some(t),
                Some(super::super::PendingArgHint::IterItem(it)) => {
                    self.infer_iter_expr_hint(&args[0], it)
                }
                None => {
                    if fn_name == "into_iter" {
                        expected
                    } else if args.len() >= 2
                        && (is_untyped_int_expr(&args[0]) || is_untyped_float_expr(&args[0]))
                        && let Some(ref fm) = tmethod
                        && let Some(FnParam::Typed { ty: p1_te, .. }) = fm.params.get(1)
                        && {
                            let is_self_te = |te: &TypeExpr| {
                                matches!(
                                    &te.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                                )
                            };
                            is_self_te(p1_te)
                                || matches!(
                                    &p1_te.kind,
                                    TypeExprKind::Ref { inner, .. } if is_self_te(inner)
                                )
                        }
                        && let Some(a1_ty) = self.quick_infer_expr_ty(&args[1])
                    {
                        let self_cand = if matches!(p1_te.kind, TypeExprKind::Ref { .. }) {
                            self.sema.types.deref_inner(a1_ty).unwrap_or(a1_ty)
                        } else {
                            a1_ty
                        };
                        if takes_ref_self {
                            Some(self.sema.types.intern_ref(false, self_cand))
                        } else {
                            Some(self_cand)
                        }
                    } else if !takes_no_self
                        && args.len() == 1
                        && (is_untyped_int_expr(&args[0]) || is_untyped_float_expr(&args[0]))
                        && let Some(exp) = expected
                        && self.sema.types.is_numeric(exp)
                        && tmethod.as_ref().is_some_and(|fm| {
                            fm.ret.as_ref().is_some_and(|rt| {
                                matches!(
                                    &rt.kind,
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                                )
                            })
                        })
                    {
                        Some(if takes_ref_self {
                            self.sema.types.intern_ref(false, exp)
                        } else {
                            exp
                        })
                    } else {
                        None
                    }
                }
            };
            let mut checked_h0: Option<HirExpr> = None;
            let mut first_arg_err: Option<RustError> = None;
            if let Some(first_arg) = args.first() {
                match self.check_expr(first_arg, first_arg_hint) {
                    Ok(h0) => {
                        checked_h0_ty = Some(h0.ty);
                        checked_h0 = Some(h0.clone());
                        // Function pointers and `Copy` opaque TAIT aliases (`Erased<T>`) are
                        // `Copy + Clone`; `Clone::clone(&x)` derefs directly.
                        if fn_name == "clone"
                            && args.len() == 1
                            && let Some(inner) = self.sema.types.deref_inner(h0.ty)
                            && (matches!(self.sema.types.get(inner), TypeKind::FnPtr(_))
                                || (self.sema.opaque_alias_underlying.contains_key(&inner)
                                    && !self.sema.type_needs_drop(inner)))
                        {
                            return Ok(Some(HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(h0),
                                },
                                ty: inner,
                                span,
                            }));
                        }
                        // Function pointers implement `fmt::Debug` and `fmt::Pointer` via `*const u8`.
                        if fn_name == "fmt"
                            && args.len() == 2
                            && let Some(inner) = self.sema.types.deref_inner(h0.ty)
                            && matches!(self.sema.types.get(inner), TypeKind::FnPtr(_))
                            && let Some(debug_tid) = self.sema.core_trait_id("fmt", "Debug")
                        {
                            let ptr_u8 = self.sema.types.intern_ptr(false, TY_U8);
                            let ref_ptr_u8 = self.sema.types.intern_ref(false, ptr_u8);
                            if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod)) = self
                                .sema
                                .find_trait_impl_method(ptr_u8, "fmt", Some(debug_tid))
                            {
                                let fid = self.instantiate_trait_method_direct(
                                    impl_idx, impl_subst, &fdecl, &fattrs, fn_mod, ptr_u8, "fmt",
                                    span,
                                )?;
                                let f_param_ty =
                                    self.sema.fn_sigs[fid.0 as usize].params.get(1).copied();
                                let h1 = self.check_expr(&args[1], f_param_ty)?;
                                let h1 = if let Some(fp) = f_param_ty {
                                    self.coerce_expr(h1, fp)?
                                } else {
                                    h1
                                };
                                let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
                                let tmp_lid = self.alloc_local(
                                    LocalName::temp("fn_ptr_dbg"),
                                    ptr_u8,
                                    false,
                                    false,
                                    span,
                                );
                                let cast_ptr = HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::Deref,
                                                expr: Box::new(h0),
                                            },
                                            ty: inner,
                                            span,
                                        }),
                                    },
                                    ty: ptr_u8,
                                    span,
                                };
                                let call_expr = HirExpr {
                                    kind: HirExprKind::CallDirect {
                                        callee: fid,
                                        args: vec![
                                            HirExpr {
                                                kind: HirExprKind::Unary {
                                                    op: UnaryOp::AddrOf,
                                                    expr: Box::new(HirExpr {
                                                        kind: HirExprKind::Local(tmp_lid),
                                                        ty: ptr_u8,
                                                        span,
                                                    }),
                                                },
                                                ty: ref_ptr_u8,
                                                span,
                                            },
                                            h1,
                                        ],
                                    },
                                    ty: ret_ty,
                                    span,
                                };
                                return Ok(Some(HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: Box::new(HirBlock {
                                            stmts: vec![HirStmt::Let {
                                                pat: Box::new(HirPat {
                                                    kind: HirPatKind::Binding {
                                                        local: tmp_lid,
                                                        by_ref: false,
                                                        subpat: None,
                                                    },
                                                    ty: ptr_u8,
                                                    span,
                                                }),
                                                init: Some(Box::new(cast_ptr)),
                                                span,
                                            }],
                                            tail: Some(Box::new(call_expr)),
                                            ty: ret_ty,
                                            span,
                                        }),
                                    },
                                    ty: ret_ty,
                                    span,
                                }));
                            }
                        }
                        // UFCS call on a trait object, e.g. `Foo::test(a)` or `Display::fmt(a, f)`.
                        if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                            && let Some(res) = self.try_emit_dyn_method_call(
                                &h0,
                                dyn_recv,
                                dyn_ty,
                                Some(trait_id),
                                fn_name,
                                &args[1..],
                                span,
                            )?
                        {
                            return Ok(Some(res));
                        }
                        let push_cand = |cands: &mut Vec<TypeId>, t: TypeId| {
                            if !cands.contains(&t) {
                                cands.push(t);
                            }
                        };
                        let unwrap_pin_or_smart = |sema: &Sema, t: TypeId| -> Option<TypeId> {
                            if let Some(inner) = sema.types.deref_inner(t) {
                                return Some(inner);
                            }
                            if let Some(inner) =
                                sema.box_inner_ty(t).or_else(|| sema.rc_inner_ty(t))
                            {
                                return Some(inner);
                            }
                            if let TypeKind::Struct(st) = sema.types.get(t)
                                && (st.name.starts_with("Pin<")
                                    || st.name.starts_with("Box<")
                                    || st.name.starts_with("Rc<")
                                    || st.name.starts_with("Arc<")
                                    || st.name.starts_with("ManuallyDrop<"))
                                && let Some(f0) = st.fields.first()
                            {
                                let pty = f0.ty;
                                return sema.types.deref_inner(pty).or(Some(pty));
                            }
                            None
                        };
                        if takes_ref_self {
                            let mut cur = h0.ty;
                            for _ in 0..4 {
                                let Some(inner) = unwrap_pin_or_smart(self.sema, cur) else {
                                    break;
                                };
                                if inner == cur {
                                    break;
                                }
                                push_cand(&mut candidate_tys, inner);
                                cur = inner;
                            }
                            push_cand(&mut candidate_tys, h0.ty);
                        } else {
                            let is_typed_self = matches!(
                                method_first_param,
                                Some(FnParam::Typed {
                                    pat: Pat {
                                        kind: PatKind::Ident { ref name, .. },
                                        ..
                                    },
                                    ..
                                }) if name == "self"
                            );
                            let mut unwrapped = Vec::new();
                            let mut cur = h0.ty;
                            for _ in 0..4 {
                                let Some(inner) = unwrap_pin_or_smart(self.sema, cur) else {
                                    break;
                                };
                                if inner == cur {
                                    break;
                                }
                                unwrapped.push(inner);
                                cur = inner;
                            }
                            if is_typed_self {
                                for u in unwrapped {
                                    push_cand(&mut candidate_tys, u);
                                }
                                push_cand(&mut candidate_tys, h0.ty);
                            } else {
                                push_cand(&mut candidate_tys, h0.ty);
                                for u in unwrapped {
                                    push_cand(&mut candidate_tys, u);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        first_arg_err = Some(e);
                    }
                }
            }
            if let Some(exp) = expected
                && !candidate_tys.contains(&exp)
            {
                candidate_tys.push(exp);
            }
            let mut inferred_trait_args: Vec<TypeId> = explicit_trait_args.clone();
            if let Some(tm) = &tmethod {
                let mut self_and_gens: Vec<GenericParam> =
                    Vec::with_capacity(1 + trait_decl.generics.len() + tm.generics.len());
                self_and_gens.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name: String::from("Self"),
                    bounds: Vec::new(),
                    default: None,
                    fn_bound: None,
                    trait_bounds: Vec::new(),
                    trait_bound_args: Vec::new(),
                    assoc_bounds: Vec::new(),
                    span,
                })));
                self_and_gens.extend(trait_decl.generics.iter().cloned());
                self_and_gens.extend(tm.generics.iter().cloned());
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                if !explicit_trait_args.is_empty() {
                    let mut ei = 0usize;
                    for gp in &trait_decl.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                            && let Some(&et) = explicit_trait_args.get(ei)
                        {
                            inf_types.insert(name.clone(), et);
                            ei += 1;
                        }
                    }
                }
                if let Some(exp) = expected
                    && let Some(ret_te) = &tm.ret
                {
                    self.sema.unify_type_expr(
                        ret_te,
                        exp,
                        &self_and_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        trait_mod,
                        None,
                    );
                } else if expected.is_none()
                    && let Some(ok_ty) = self.try_ok_hint
                    && let Some(ret_te) = &tm.ret
                    && let TypeExprKind::Path {
                        segs: rsegs,
                        args: rargs,
                    } = &ret_te.kind
                    && let Some(GenericArg::Type(ok_te)) = rargs.first()
                    && matches!(rsegs.last().map(String::as_str), Some("Result" | "Option"))
                {
                    self.sema.unify_type_expr(
                        ok_te,
                        ok_ty,
                        &self_and_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        trait_mod,
                        None,
                    );
                }
                for (idx, (p, a)) in tm.params.iter().zip(args.iter()).enumerate() {
                    if let FnParam::Typed { ty: pte, .. } = p {
                        let aty = if idx == 0 {
                            checked_h0_ty
                        } else {
                            self.quick_infer_expr_ty(a).or_else(|| {
                                if !inf_types.contains_key("Self")
                                    && super::super::ast_util::type_expr_mentions_ident(pte, "Self")
                                {
                                    self.check_expr(a, None).ok().map(|h| h.ty)
                                } else {
                                    None
                                }
                            })
                        };
                        if let Some(aty) = aty {
                            self.sema.unify_type_expr(
                                pte,
                                aty,
                                &self_and_gens,
                                &mut inf_types,
                                &mut inf_consts,
                                trait_mod,
                                None,
                            );
                        }
                    }
                }
                if !inf_types
                    .get("Self")
                    .is_some_and(|&s| self.sema.type_implements_trait(s, trait_id))
                {
                    for gp in &trait_decl.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name, assoc_bounds, ..
                            } = __tp.as_ref()
                            && let Some(&g_ty) = inf_types.get(name)
                        {
                            for (bpath, aname, ate) in assoc_bounds {
                                if matches!(
                                    &ate.kind,
                                    TypeExprKind::Path { segs: s, args: a }
                                        if s.len() == 1 && a.is_empty() && s[0] == "Self"
                                ) && let Some(btid) =
                                    self.sema.resolve_trait_path(bpath, trait_mod)
                                    && let Some(aty) =
                                        self.sema.resolve_assoc_type(g_ty, Some(btid), aname)
                                {
                                    inf_types.insert(String::from("Self"), aty);
                                    break;
                                }
                            }
                            if inf_types
                                .get("Self")
                                .is_some_and(|&s| self.sema.type_implements_trait(s, trait_id))
                            {
                                break;
                            }
                        }
                    }
                }
                if takes_no_self
                    && !inf_types
                        .get("Self")
                        .is_some_and(|&s| self.sema.type_implements_trait(s, trait_id))
                    && let Some(h0_ty) = checked_h0_ty
                {
                    // Infer `Self` for associated-type-constrained UFCS calls like
                    // `Binding::from_raw(raw: Self::Raw)` or
                    // `Binding::from_raw_opt<T>(raw: T) where Self: Binding<Raw = T>`.
                    let assoc_req: Option<(String, TypeId)> =
                        if let Some(FnParam::Typed { ty: p0_te, .. }) = tm.params.first() {
                            match &p0_te.kind {
                                TypeExprKind::Path { segs: ps, args: pa }
                                    if ps.len() == 2 && ps[0] == "Self" && pa.is_empty() =>
                                {
                                    Some((ps[1].clone(), h0_ty))
                                }
                                TypeExprKind::Path { segs: ps, args: pa }
                                    if ps.len() == 1 && pa.is_empty() =>
                                {
                                    let gp_name = &ps[0];
                                    tm.where_assoc_bounds.iter().find_map(
                                        |(lhs_te, _, aname, rhs_te)| {
                                            let lhs_is_self = matches!(
                                                &lhs_te.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && segs[0] == "Self"
                                            );
                                            let rhs_is_gp = matches!(
                                                &rhs_te.kind,
                                                TypeExprKind::Path { segs, args }
                                                    if segs.len() == 1
                                                        && args.is_empty()
                                                        && segs[0] == *gp_name
                                            );
                                            (lhs_is_self && rhs_is_gp)
                                                .then(|| (aname.clone(), h0_ty))
                                        },
                                    )
                                }
                                _ => None,
                            }
                        } else {
                            None
                        };
                    if let Some((assoc_name, want_assoc_ty)) = assoc_req {
                        self.sema.sync_trait_impl_index();
                        let impl_idxs = self
                            .sema
                            .trait_impls_by_trait
                            .get(&trait_id)
                            .cloned()
                            .unwrap_or_default();
                        let mut uniq_self: Option<TypeId> = None;
                        let mut multi = false;
                        for idx in impl_idxs {
                            let Some(rt) = self.sema.trait_impls[idx].resolved_target else {
                                continue;
                            };
                            if self
                                .sema
                                .resolve_assoc_type(rt, Some(trait_id), &assoc_name)
                                == Some(want_assoc_ty)
                            {
                                if uniq_self.is_some_and(|u| u != rt) {
                                    multi = true;
                                    break;
                                }
                                uniq_self = Some(rt);
                            }
                        }
                        if !multi && let Some(rt) = uniq_self {
                            inf_types.insert(String::from("Self"), rt);
                        }
                    }
                }
                if let Some(&self_cand) = inf_types.get("Self")
                    && !candidate_tys.contains(&self_cand)
                {
                    candidate_tys.insert(0, self_cand);
                }
                if inferred_trait_args.is_empty() && !trait_decl.generics.is_empty() {
                    let mut def_sub = SubstEnv::default();
                    for (k, &v) in &inf_types {
                        def_sub.types.insert(k.clone(), v);
                    }
                    let self_cand = inf_types.get("Self").copied().or_else(|| {
                        candidate_tys
                            .first()
                            .map(|&ct| self.sema.types.deref_inner(ct).unwrap_or(ct))
                    });
                    for gp in &trait_decl.generics {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam { name, default, .. } = __tp.as_ref()
                        {
                            if let Some(&t) = inf_types.get(name) {
                                inferred_trait_args.push(t);
                            } else if let Some(def_te) = default {
                                self.sema.push_subst(def_sub.clone());
                                let dt = self.sema.resolve_type(def_te, trait_mod, self_cand).ok();
                                self.sema.pop_subst();
                                if let Some(t) = dt {
                                    def_sub.types.insert(name.clone(), t);
                                    inferred_trait_args.push(t);
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
            if inferred_trait_args.is_empty() && !trait_decl.generics.is_empty() {
                if let Some(first_arg) = args.first()
                    && let ExprKind::Path {
                        segs: aseg,
                        args: __pa,
                    } = &first_arg.kind
                    && aseg.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(hints) = self.param_trait_bound_hints.get(&aseg[0])
                    && let Some((_, bargs)) = hints
                        .iter()
                        .find(|(bt, ba)| *bt == trait_id && !ba.is_empty())
                {
                    inferred_trait_args = bargs.clone();
                }
                if inferred_trait_args.is_empty() {
                    'ty_hints: for &ct in &candidate_tys {
                        let mut cur = ct;
                        loop {
                            if let Some(hints) = self.ty_trait_bound_hints.get(&cur)
                                && let Some((_, bargs)) = hints
                                    .iter()
                                    .find(|(bt, ba)| *bt == trait_id && !ba.is_empty())
                            {
                                inferred_trait_args = bargs.clone();
                                break 'ty_hints;
                            }
                            let Some(inner) = self.sema.types.deref_inner(cur) else {
                                break;
                            };
                            cur = inner;
                        }
                    }
                }
            }
            let search_passes: &[bool] = if inferred_trait_args.is_empty() {
                &[false]
            } else {
                &[true, false]
            };
            for &use_targs in search_passes {
                for &cand_ty in &candidate_tys {
                    if let Some(&fid) = self.sema.local_trait_impl_methods.get(&(
                        cand_ty,
                        trait_id,
                        fn_name.clone(),
                    )) {
                        self.sema.ensure_rpit_fn_checked(fid)?;
                        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                        if sig.params.len() == args.len() {
                            let mut hargs = Vec::with_capacity(args.len());
                            for (i, (a, &pt)) in args.iter().zip(sig.params.iter()).enumerate() {
                                let ha = if i == 0
                                    && let Some(h0) = checked_h0.take()
                                {
                                    h0
                                } else {
                                    self.check_expr(a, Some(pt))?
                                };
                                hargs.push(self.coerce_expr(ha, pt)?);
                            }
                            return Ok(Some(HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: fid,
                                    args: hargs,
                                },
                                ty: sig.ret,
                                span,
                            }));
                        }
                    }
                    if matches!(self.sema.types.get(cand_ty), TypeKind::DynTrait(_))
                        && !args.is_empty()
                    {
                        let h0 = if let Some(h) = checked_h0.clone() {
                            h
                        } else {
                            self.check_expr(&args[0], None)?
                        };
                        if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                            && let Some(res) = self.try_emit_dyn_method_call(
                                &h0,
                                dyn_recv,
                                dyn_ty,
                                Some(trait_id),
                                fn_name,
                                &args[1..],
                                span,
                            )?
                        {
                            return Ok(Some(res));
                        }
                    }
                    let found_m = if use_targs {
                        self.sema.find_trait_impl_method_with_trait_args(
                            cand_ty,
                            fn_name,
                            Some(trait_id),
                            &inferred_trait_args,
                        )
                    } else {
                        self.sema
                            .find_trait_impl_method(cand_ty, fn_name, Some(trait_id))
                    };
                    if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod)) = found_m {
                        let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                        let (self_recv, call_args) =
                            if matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                && let Some(h0) = checked_h0.take()
                            {
                                (Some((h0, args[0].span)), &args[1..])
                            } else {
                                (None, args)
                            };
                        return self
                            .call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                Some(cand_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                self_recv,
                                call_args,
                                expected,
                                span,
                            )
                            .map(Some);
                    }
                }
            }
            if let Some(err) = first_arg_err
                && tmethod.is_some()
            {
                return Err(err);
            }
        }
        Ok(None)
    }

    pub(super) fn find_assoc_trait_method_by_args(
        &mut self,
        target_ty: TypeId,
        fn_name: &str,
        arg_tys: &[TypeId],
        required_trait: Option<TraitId>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize)> {
        self.sema.sync_trait_impl_index();
        let fn_key = String::from(fn_name);
        let mut concrete_cands: Vec<usize> = self
            .sema
            .trait_impl_concrete_methods
            .get(&(target_ty, fn_key.clone()))
            .cloned()
            .unwrap_or_default();
        let mut generic_cands: Vec<usize> = Vec::new();
        if let Some(v) = self.sema.trait_impl_method_by_head.get(&(
            fn_key.clone(),
            crate::rust::sema::ImplTargetHead::Concrete(target_ty),
        )) {
            generic_cands.extend_from_slice(v);
        }
        if let Some(sh) = self.sema.secondary_head_for_ty(target_ty)
            && let Some(v) = self
                .sema
                .trait_impl_method_by_head
                .get(&(fn_key.clone(), sh))
        {
            generic_cands.extend_from_slice(v);
        }
        if let Some(v) = self
            .sema
            .trait_impl_method_by_head
            .get(&(fn_key, crate::rust::sema::ImplTargetHead::Unresolved))
        {
            generic_cands.extend_from_slice(v);
        }
        if let Some((b0, _, b2)) = self.sema.trait_impl_method_index.get(fn_name) {
            concrete_cands.extend(b0.iter().copied());
            generic_cands.extend(b2.iter().copied());
        }
        type TraitCallCandidate = (usize, SubstEnv, FnDecl, Vec<Attr>, usize);
        let mut best_match: Option<(u8, TraitCallCandidate)> = None;
        let from_tid = self.sema.core_trait_id("convert", "From");
        let try_from_tid = self.sema.core_trait_id("convert", "TryFrom");
        let default_tid = self.sema.core_trait_id("default", "Default");
        for concrete_only in [true, false] {
            let cands = if concrete_only {
                &concrete_cands
            } else {
                &generic_cands
            };
            for &idx in cands {
                let imp_ref = &self.sema.trait_impls[idx];
                if let Some(rt) = required_trait
                    && imp_ref.trait_id != Some(rt)
                {
                    continue;
                }
                let is_concrete =
                    imp_ref.resolved_target.is_some() || imp_ref.block.generics.is_empty();
                if is_concrete != concrete_only {
                    continue;
                }
                let imp_resolved = if let Some(rt) = imp_ref.resolved_target {
                    Some(rt)
                } else if imp_ref.block.generics.is_empty() {
                    let target_te = imp_ref.block.target.clone();
                    let imp_mod = imp_ref.mod_id;
                    let saved = core::mem::take(&mut self.sema.subst_stack);
                    let resolved = self.sema.resolve_type(&target_te, imp_mod, None).ok();
                    self.sema.subst_stack = saved;
                    if let Some(rt) = resolved {
                        self.sema.trait_impls[idx].resolved_target = Some(rt);
                    }
                    resolved
                } else {
                    None
                };
                let imp = self.sema.trait_impls[idx].clone();
                let mut needs_post_validate = false;
                let mut subst = if let Some(rt) = imp_resolved {
                    if rt != target_ty {
                        continue;
                    }
                    SubstEnv::default()
                } else {
                    let targs = imp
                        .block
                        .trait_path
                        .as_ref()
                        .map_or_else(Vec::new, |(_, a)| a.clone());
                    if let Some(s) = self.sema.match_impl_target_with_trait_args(
                        &imp.block.generics,
                        &imp.block.target,
                        target_ty,
                        imp.trait_id,
                        &targs,
                        &[],
                        imp.mod_id,
                    ) {
                        if !self
                            .sema
                            .satisfies_subst_bounds(&s, &imp.block.generics, imp.mod_id, 1)
                        {
                            continue;
                        }
                        s
                    } else {
                        let mut partial_t = BTreeMap::new();
                        let mut partial_c = BTreeMap::new();
                        self.sema.unify_type_expr(
                            &imp.block.target,
                            target_ty,
                            &imp.block.generics,
                            &mut partial_t,
                            &mut partial_c,
                            imp.mod_id,
                            None,
                        );
                        if let Some(rt) = self.try_resolve_under(
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            None,
                            &partial_t,
                            &partial_c,
                        ) && rt != target_ty
                        {
                            continue;
                        }
                        needs_post_validate = true;
                        SubstEnv {
                            types: partial_t,
                            consts: partial_c,
                            ..SubstEnv::default()
                        }
                    }
                };
                let Some((fdecl, fattrs, fn_mod)) =
                    self.sema.lookup_trait_impl_or_default_method(&imp, fn_name)
                else {
                    continue;
                };
                if fdecl.params.len() != arg_tys.len() {
                    continue;
                }
                let is_default_method = self.sema.trait_impl_uses_default_method(&imp, fn_name);
                let targs = imp
                    .block
                    .trait_path
                    .as_ref()
                    .map_or_else(Vec::new, |(_, a)| a.clone());
                if !needs_post_validate {
                    self.sema.bind_trait_impl_header_type_args_ex(
                        &imp.block.generics,
                        imp.trait_id,
                        &targs,
                        imp.mod_id,
                        imp.block.span,
                        target_ty,
                        &mut subst,
                        is_default_method,
                    );
                }
                let mut inf_t = subst.types.clone();
                let mut inf_c = subst.consts.clone();
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut ok = true;
                if is_default_method
                    && needs_post_validate
                    && let Some(tid) = imp.trait_id
                {
                    let tr_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                    let mut tr_all_gens = tr_gens.clone();
                    tr_all_gens.extend(fdecl.generics.iter().cloned());
                    let mut tr_inf_t = BTreeMap::new();
                    let mut tr_inf_c = BTreeMap::new();
                    for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                        let pte = match p {
                            FnParam::Typed { ty, .. } => ty,
                            FnParam::SelfParam { is_ref, is_mut, .. } => {
                                let exp_self = if *is_ref {
                                    self.sema.types.intern_ref(*is_mut, target_ty)
                                } else {
                                    target_ty
                                };
                                let ok_self = aty == exp_self
                                    || (*is_ref
                                        && !*is_mut
                                        && self.sema.types.deref_inner(aty) == Some(target_ty));
                                if !ok_self {
                                    ok = false;
                                    break;
                                }
                                continue;
                            }
                        };
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &tr_all_gens,
                            &mut tr_inf_t,
                            &mut tr_inf_c,
                            fn_mod,
                            Some(target_ty),
                        );
                        if let Some(rpty) = self.try_resolve_under(
                            pte,
                            fn_mod,
                            Some(target_ty),
                            None,
                            &tr_inf_t,
                            &tr_inf_c,
                        ) && rpty != aty
                        {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        for (gp, ga) in tr_gens.iter().zip(targs.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(imp_te)) = (gp, ga)
                                && let TypeGenericParam { name: tname, .. } = __tp.as_ref()
                                && let Some(&tt) = tr_inf_t.get(tname)
                            {
                                self.sema.unify_type_expr(
                                    imp_te,
                                    tt,
                                    &imp.block.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    imp.mod_id,
                                    Some(target_ty),
                                );
                            }
                        }
                    }
                } else {
                    for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                        let pte = match p {
                            FnParam::Typed { ty, .. } => ty,
                            FnParam::SelfParam { is_ref, is_mut, .. } => {
                                let exp_self = if *is_ref {
                                    self.sema.types.intern_ref(*is_mut, target_ty)
                                } else {
                                    target_ty
                                };
                                let ok_self = aty == exp_self
                                    || (*is_ref
                                        && !*is_mut
                                        && self.sema.types.deref_inner(aty) == Some(target_ty));
                                if !ok_self {
                                    ok = false;
                                    break;
                                }
                                continue;
                            }
                        };
                        self.sema.unify_type_expr(
                            pte,
                            aty,
                            &all_gens,
                            &mut inf_t,
                            &mut inf_c,
                            fn_mod,
                            Some(target_ty),
                        );
                        if let Some(rpty) = self.try_resolve_under(
                            pte,
                            fn_mod,
                            Some(target_ty),
                            Some(&subst),
                            &inf_t,
                            &inf_c,
                        ) {
                            if rpty != aty {
                                ok = false;
                                break;
                            }
                        } else {
                            fn pte_may_defer_resolve(te: &TypeExpr) -> bool {
                                match &te.kind {
                                    TypeExprKind::Qualified(_)
                                    | TypeExprKind::ImplTrait(_)
                                    | TypeExprKind::ImplFn(_)
                                    | TypeExprKind::DynTrait(_)
                                    | TypeExprKind::Impl(_)
                                    | TypeExprKind::Dyn(_)
                                    | TypeExprKind::Infer => true,
                                    TypeExprKind::Path { segs, args } => {
                                        (segs.first().map(String::as_str) == Some("Self")
                                            && segs.len() > 1)
                                            || args.iter().any(|ga| match ga {
                                                GenericArg::Type(t) => pte_may_defer_resolve(t),
                                                _ => false,
                                            })
                                    }
                                    TypeExprKind::Ref { inner, .. }
                                    | TypeExprKind::Ptr { inner, .. }
                                    | TypeExprKind::Slice(inner)
                                    | TypeExprKind::Array(inner, _) => pte_may_defer_resolve(inner),
                                    TypeExprKind::Tuple(es) => es.iter().any(pte_may_defer_resolve),
                                    TypeExprKind::FnPtr(__fp) => {
                                        let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
                                        params.iter().any(pte_may_defer_resolve)
                                            || ret.as_deref().is_some_and(pte_may_defer_resolve)
                                    }
                                    TypeExprKind::Never => false,
                                }
                            }
                            if all_gens.is_empty() || !pte_may_defer_resolve(pte) {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                if ok && !fdecl.generics.is_empty() {
                    let fn_subst = SubstEnv {
                        types: inf_t.clone(),
                        consts: inf_c.clone(),
                        ..SubstEnv::default()
                    };
                    if !self
                        .sema
                        .satisfies_subst_bounds(&fn_subst, &fdecl.generics, fn_mod, 1)
                    {
                        ok = false;
                    }
                }
                if ok && needs_post_validate {
                    let has_unbound = imp.block.generics.iter().any(|gp| match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            !inf_t.contains_key(name)
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            !inf_c.contains_key(name)
                        }
                    });
                    if has_unbound {
                        self.propagate_trait_bound_args(
                            &all_gens, &mut inf_t, &mut inf_c, imp.mod_id,
                        );
                        let self_hints = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get("Self"))
                            .cloned()
                            .unwrap_or_default();
                        for gp in &imp.block.generics {
                            let GenericParam::Type(__tp) = gp else {
                                continue;
                            };
                            let TypeGenericParam {
                                name,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref();
                            let Some(&bt) = inf_t.get(name) else {
                                continue;
                            };
                            let mut hints = self
                                .ty_trait_bound_hints
                                .get(&bt)
                                .cloned()
                                .unwrap_or_default();
                            if Some(bt) == self.self_ty {
                                hints.extend(self_hints.iter().cloned());
                            }
                            for (bpath, bargs) in trait_bound_args {
                                let Some(btid) = self.sema.resolve_trait_path(bpath, imp.mod_id)
                                else {
                                    continue;
                                };
                                for (htid, hargs) in &hints {
                                    if *htid != btid || hargs.len() != bargs.len() {
                                        continue;
                                    }
                                    let compat = bargs.iter().zip(hargs.iter()).all(|(ga, &ht)| {
                                        let GenericArg::Type(te) = ga else {
                                            return true;
                                        };
                                        match self.try_resolve_under(
                                            te,
                                            imp.mod_id,
                                            Some(target_ty),
                                            Some(&subst),
                                            &inf_t,
                                            &inf_c,
                                        ) {
                                            Some(rt) => rt == ht,
                                            None => true,
                                        }
                                    });
                                    if compat {
                                        for (ga, &ht) in bargs.iter().zip(hargs.iter()) {
                                            if let GenericArg::Type(te) = ga {
                                                self.sema.unify_type_expr(
                                                    te,
                                                    ht,
                                                    &all_gens,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    imp.mod_id,
                                                    Some(target_ty),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    for gp in &imp.block.generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&t) = inf_t.get(name) {
                                    subst.types.insert(name.clone(), t);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&c) = inf_c.get(name) {
                                    subst.consts.insert(name.clone(), c);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                    }
                    if ok {
                        let resolved_target = self.try_resolve_under(
                            &imp.block.target,
                            imp.mod_id,
                            None,
                            Some(&subst),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        );
                        if resolved_target != Some(target_ty)
                            || !self.sema.satisfies_subst_bounds(
                                &subst,
                                &imp.block.generics,
                                imp.mod_id,
                                1,
                            )
                        {
                            ok = false;
                        } else {
                            self.sema.bind_trait_impl_header_type_args_ex(
                                &imp.block.generics,
                                imp.trait_id,
                                &targs,
                                imp.mod_id,
                                imp.block.span,
                                target_ty,
                                &mut subst,
                                is_default_method,
                            );
                        }
                    }
                }
                if ok {
                    let in_scope = imp.trait_id.is_some_and(|tid| {
                        Some(tid) == from_tid
                            || Some(tid) == try_from_tid
                            || Some(tid) == default_tid
                            || self.sema.traits[tid.0 as usize].mod_id == self.mod_id
                            || self.sema.modules[self.mod_id]
                                .traits
                                .values()
                                .any(|&t| t == tid)
                    });
                    let score: u8 = match (in_scope, fdecl.generics.is_empty(), concrete_only) {
                        (true, true, true) => 0,
                        (true, true, false) => 1,
                        (true, false, true) => 2,
                        (true, false, false) => 3,
                        (false, true, true) => 4,
                        (false, true, false) => 5,
                        (false, false, true) => 6,
                        (false, false, false) => 7,
                    };
                    if score == 0 {
                        return Some((idx, subst, fdecl, fattrs, fn_mod));
                    }
                    if best_match.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        best_match = Some((score, (idx, subst, fdecl, fattrs, fn_mod)));
                    }
                }
            }
        }
        best_match.map(|(_, m)| m)
    }
}
