//! `match` arm expected-type inference, arm checking, exhaustiveness, and coercion.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_match_arms(
        &mut self,
        hs: HirExpr,
        arms: &[MatchArm],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let sty = hs.ty;
        let mut hir_arms = Vec::with_capacity(arms.len());
        fn is_untyped_arm_expr(e: &Expr) -> bool {
            if is_untyped_int_expr(e) || is_untyped_float_expr(e) || is_bare_none_path(e) {
                return true;
            }
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    if args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                    {
                        if matches!(segs.last().map(String::as_str), Some("Some" | "Ok" | "Err")) {
                            return is_untyped_arm_expr(&args[0]);
                        }
                        if segs.len() >= 2
                            && segs[segs.len() - 2] == "Cow"
                            && segs.last().map(String::as_str) == Some("Owned")
                        {
                            return true;
                        }
                    }
                    args.iter().any(is_bare_none_path)
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                        && method == "then_some"
                        && args.len() == 1 =>
                {
                    is_untyped_arm_expr(&args[0])
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { args, .. } = __mc.as_ref()
                        && args.iter().any(is_bare_none_path) =>
                {
                    true
                }
                ExprKind::Tuple(es) => es.iter().any(is_untyped_arm_expr),
                ExprKind::Array(es) => es.is_empty() || es.iter().all(is_untyped_arm_expr),
                ExprKind::MethodCall(__mc3)
                    if let MethodCallExpr {
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc3.as_ref()
                        && matches!(method.as_str(), "collect" | "into" | "try_into")
                        && ty_args.is_empty()
                        && args.is_empty() =>
                {
                    true
                }
                ExprKind::MethodCall(__mc4) => {
                    let MethodCallExpr { receiver, .. } = __mc4.as_ref();
                    let mut root = receiver.as_ref();
                    while let ExprKind::MethodCall(__mc) = &root.kind
                        && let MethodCallExpr { receiver: r, .. } = __mc.as_ref()
                    {
                        root = r;
                    }
                    matches!(&root.kind, ExprKind::Array(es) if es.is_empty())
                }
                ExprKind::Block { block, .. } => {
                    block.tail.as_deref().is_some_and(is_untyped_arm_expr)
                }
                ExprKind::If { .. } | ExprKind::IfLet(_) => {
                    let (then_blk, else_expr) = match &e.kind {
                        ExprKind::If {
                            then_blk,
                            else_expr,
                            ..
                        } => (then_blk.as_ref(), else_expr),
                        ExprKind::IfLet(il) => (&il.then_blk, &il.else_expr),
                        _ => unreachable!(),
                    };
                    fn is_div_e(e: &Expr) -> bool {
                        match &e.kind {
                            ExprKind::Return { .. }
                            | ExprKind::Break { .. }
                            | ExprKind::Continue { .. }
                            | ExprKind::Panic(_) => true,
                            ExprKind::Block { block, .. } => block
                                .tail
                                .as_deref()
                                .is_some_and(is_div_e)
                                || (block.tail.is_none()
                                    && block.stmts.last().is_some_and(|st| {
                                        matches!(&st.kind, StmtKind::Expr { expr: se, .. } if is_div_e(se))
                                    })),
                            _ => false,
                        }
                    }
                    let then_div = then_blk
                        .tail
                        .as_deref()
                        .is_some_and(is_div_e)
                        || (then_blk.tail.is_none()
                            && then_blk.stmts.last().is_some_and(|st| {
                                matches!(&st.kind, StmtKind::Expr { expr: se, .. } if is_div_e(se))
                            }));
                    let then_u = then_blk.tail.as_deref().is_some_and(is_untyped_arm_expr);
                    let else_div = else_expr.as_deref().is_some_and(is_div_e);
                    let else_u = else_expr.as_deref().is_none_or(is_untyped_arm_expr);
                    (then_u && (else_u || else_div)) || (then_div && else_u && !else_div)
                }
                _ => false,
            }
        }
        // If `expected` came from a `*v` deref hint (`Result<&U, E>`) on a
        // `ready!(e)` match whose scrutinee resolved to `Poll<Result<Box<U>, E>>`,
        // let the match yield the actual `Result<Box<U>, E>` rather than coercing to `&U`.
        let effective_expected = expected.map(|exp_ty| {
            if let TypeKind::Enum(poll_et) = self.sema.types.get(sty).clone()
                && poll_et.variants.iter().any(|v| v.name == "Pending")
                && let Some(ready_v) = poll_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Ready" && v.fields.len() == 1)
            {
                let r_inner = ready_v.fields[0].ty;
                if r_inner != exp_ty
                    && let (Some((rg1, ra1)), Some((rg2, ra2))) = (
                        self.sema.mono_type_origin.get(&r_inner).cloned(),
                        self.sema.mono_type_origin.get(&exp_ty).cloned(),
                    )
                    && rg1 == rg2
                    && ra1.len() == 2
                    && ra2.len() == 2
                    && let (MonoArg::Type(ok1), MonoArg::Type(ok2)) = (&ra1[0], &ra2[0])
                    && let Some(box_in) = self.sema.box_inner_ty(*ok1)
                    && self.sema.types.deref_inner(*ok2) == Some(box_in)
                {
                    return r_inner;
                }
            }
            exp_ty
        });
        let effective_expected = effective_expected.filter(|&exp_ty| {
            let is_opt_exp = self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|&(og, _)| Some(og) == self.sema.core_option_gid());
            if is_opt_exp || arms.is_empty() {
                return true;
            }
            let all_opt_arms = arms.iter().all(|a| {
                is_bare_none_path(&a.body)
                    || matches!(
                        &a.body.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Some")
                                )
                    )
            });
            !all_opt_arms
        });
        let mut res_ty: Option<TypeId> = effective_expected.or_else(|| {
            // Before checking arms left-to-right (where an arm constructing a 1-param
            // generic enum with a default type param like `MaybeType<T = ValType>::UnknownRef`
            // would eagerly fill the default), scan all arms for a constraining variant
            // (e.g. `MaybeType::Known(ref_ty)` -> `MaybeType<RefType>`).
            if arms.len() >= 2 {
                let mut common_egid: Option<GenericTypeId> = None;
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                for a in arms {
                    let (blk_opt, tail_e) = match &a.body.kind {
                        ExprKind::Block { block, .. } => {
                            let Some(t) = block.tail.as_deref() else {
                                continue;
                            };
                            (Some(block), t)
                        }
                        _ => (None, &a.body),
                    };
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&a.pat, sty, "");
                    if let Some(b) = blk_opt {
                        for st in &b.stmts {
                            if let StmtKind::Let(__ls) = &st.kind && let LetStmt { pat, ty, init, .. } = __ls.as_ref() {
                                let bty = ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie))
                                    });
                                if let Some(bt) = bty {
                                    self.push_pat_hint_bindings(pat, bt, "");
                                } else {
                                    self.push_pat_shadow_none(pat, "");
                                }
                            }
                        }
                    }
                    if let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &tail_e.kind
                        && cargs.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some((egid, vidx)) = self
                            .sema
                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                        && common_egid.is_none_or(|g| g == egid)
                    {
                        let tpl = self.sema.generic_types[egid.0 as usize].clone();
                        if tpl.generics.len() == 1
                            && matches!(
                                &tpl.generics[0],
                                GenericParam::Type(__tp) if matches!(__tp.as_ref(), TypeGenericParam {
                                    default: Some(_),
                                    ..
                                }))
                            && let GenericTypeKind::Enum(ed) = &tpl.kind
                            && let StructKind::Tuple(fte_list) = &ed.variants[vidx].kind
                            && fte_list.len() == 1
                        {
                            common_egid = Some(egid);
                            if let Some(aty) = self.quick_infer_expr_ty_ex(&cargs[0], true)
                                && aty != TY_NEVER
                            {
                                self.sema.unify_type_expr(
                                    &fte_list[0].ty,
                                    aty,
                                    &tpl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                    }
                    self.hint_env.truncate(mark);
                }
                if let Some(egid) = common_egid {
                    let tpl = &self.sema.generic_types[egid.0 as usize];
                    if let GenericParam::Type(__tp) = &tpl.generics[0] && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                        && let Some(&t0) = inf_types.get(g0.as_str())
                        && let Ok(inst) = self.sema.instantiate_generic_type_mono(
                            egid,
                            vec![MonoArg::Type(t0)],
                            span,
                        )
                    {
                        return Some(inst);
                    }
                }
            }
            for a in arms {
                let allow_quick = matches!(
                    &a.body.kind,
                    ExprKind::Call { callee, args }
                        if args.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.len() >= 2
                                        && segs[segs.len() - 2] == "Cow"
                                        && matches!(
                                            segs.last().map(String::as_str),
                                            Some("Borrowed" | "Owned" | "from")
                                        )
                            )
                ) || matches!(
                    &a.body.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); matches!(method.as_str(), "map_or" | "map_or_else") && args.len() == 2 });
                if is_untyped_arm_expr(&a.body)
                    || (!allow_quick && self.expr_has_unbound_generic_ret(&a.body))
                {
                    continue;
                }
                let mark = self.hint_env.len();
                self.push_pat_hint_bindings(&a.pat, sty, "");
                let cand = self.quick_infer_expr_ty(&a.body);
                self.hint_env.truncate(mark);
                if let Some(t) = cand
                    && t != TY_NEVER
                {
                    return Some(t);
                }
            }
            if arms.len() >= 2 {
                return crate::rust::sema::infer_cx::solve_expr_stmts::solve_match_arms_ty(
                    self, sty, arms, span,
                );
            }
            None
        });
        if res_ty.is_none()
            && arms.len() >= 2
            && arms.iter().any(|a| {
                let tail = match &a.body.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(&a.body),
                    _ => &a.body,
                };
                is_bare_none_path(tail)
            })
            && let Some(opt_gid) = self.sema.core_option_gid()
        {
            for a in arms {
                let tail = match &a.body.kind {
                    ExprKind::Block { block, .. } => block.tail.as_deref().unwrap_or(&a.body),
                    _ => &a.body,
                };
                if let ExprKind::MethodCall(__mc) = &tail.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref()
                    && method == "into"
                    && ty_args.is_empty()
                    && args.is_empty()
                {
                    let mark = self.hint_env.len();
                    self.push_pat_hint_bindings(&a.pat, sty, "");
                    let rty = self.quick_infer_expr_ty(receiver);
                    self.hint_env.truncate(mark);
                    if let Some(t) = rty
                        && t != TY_NEVER
                        && !self.sema.types.is_unsized(t)
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(t)],
                            span,
                        )
                    {
                        res_ty = Some(ot);
                        break;
                    }
                }
            }
        }
        // Combine partial 2-param generic enum variants across match arms
        // (e.g. `Ok(a)` + `Err(b)` -> `Result<A, B>`, including inside blocks
        // and tuple elements like `(op, lhs, Ok(rhs))` + `(op, lhs, Err(imm))`).
        if res_ty.is_none() && arms.len() >= 2 {
            let push_block_lets = |this: &mut Self, b: &Block| {
                for st in &b.stmts {
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                    {
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| init.as_ref().and_then(|ie| this.quick_infer_expr_ty(ie)));
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, "");
                        } else {
                            this.push_pat_shadow_none(pat, "");
                        }
                    }
                }
            };
            let combine_2param_exprs = |this: &mut Self,
                                        items: &[(&Pat, Option<&Block>, &Expr)]|
             -> Option<TypeId> {
                let mut common_egid: Option<GenericTypeId> = None;
                let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
                let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                let mut never_unifies: Vec<(GenericTypeId, TypeExpr)> = Vec::new();
                #[allow(clippy::type_complexity)]
                let mut deferred_tuples: Vec<(
                    GenericTypeId,
                    usize,
                    TypeExpr,
                    &Pat,
                    Option<&Block>,
                    &[Expr],
                )> = Vec::new();
                for &(pat, blk_opt, expr_item) in items {
                    let mark = this.hint_env.len();
                    this.push_pat_hint_bindings(pat, sty, "");
                    if let Some(b) = blk_opt {
                        push_block_lets(this, b);
                    }
                    if let ExprKind::Call {
                        callee,
                        args: cargs,
                    } = &expr_item.kind
                        && cargs.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && let Some((egid, vidx)) = this
                            .sema
                            .resolve_generic_enum_variant_path(segs, this.mod_id)
                    {
                        if common_egid.is_none_or(|g| g == egid) {
                            let tpl = this.sema.generic_types[egid.0 as usize].clone();
                            if tpl.generics.len() == 2
                                && let GenericTypeKind::Enum(ed) = &tpl.kind
                                && let StructKind::Tuple(fte_list) = &ed.variants[vidx].kind
                                && fte_list.len() == 1
                            {
                                if let Some(aty) = this.quick_infer_expr_ty_ex(&cargs[0], true) {
                                    common_egid = Some(egid);
                                    if aty == TY_NEVER {
                                        never_unifies.push((egid, fte_list[0].ty.clone()));
                                    } else {
                                        this.sema.unify_type_expr(
                                            &fte_list[0].ty,
                                            aty,
                                            &tpl.generics,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            tpl.mod_id,
                                            None,
                                        );
                                    }
                                } else if let ExprKind::Tuple(tup_es) = &cargs[0].kind
                                    && !tup_es.is_empty()
                                {
                                    common_egid = Some(egid);
                                    deferred_tuples.push((
                                        egid,
                                        vidx,
                                        fte_list[0].ty.clone(),
                                        pat,
                                        blk_opt,
                                        tup_es.as_slice(),
                                    ));
                                }
                            }
                        }
                    } else if let Some(cty) = this.quick_infer_expr_ty(expr_item)
                        && let Some((ogid, margs)) = this.sema.mono_type_origin.get(&cty).cloned()
                        && margs.len() == 2
                        && common_egid.is_none_or(|g| g == ogid)
                    {
                        let tpl = &this.sema.generic_types[ogid.0 as usize];
                        if tpl.generics.len() == 2 {
                            common_egid = Some(ogid);
                            for (gp, ma) in tpl.generics.iter().zip(margs.iter()) {
                                if let (GenericParam::Type(__tp), MonoArg::Type(mt)) = (gp, ma)
                                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                                {
                                    inf_types.entry(name.clone()).or_insert(*mt);
                                }
                            }
                        }
                    }
                    this.hint_env.truncate(mark);
                }
                let egid = common_egid?;
                if inf_types.len() < 2 && deferred_tuples.len() >= 2 {
                    let first_vidx = deferred_tuples[0].1;
                    let arity = deferred_tuples[0].5.len();
                    let matching: Vec<_> = deferred_tuples
                        .iter()
                        .filter(|(g, vi, _, _, _, es)| {
                            *g == egid && *vi == first_vidx && es.len() == arity
                        })
                        .collect();
                    if matching.len() >= 2 {
                        let mut slot_tys = Vec::with_capacity(arity);
                        let mut all_ok = true;
                        for slot in 0..arity {
                            let mut direct_ty = None;
                            for &&(_, _, _, pat, blk_opt, es) in &matching {
                                let mark = this.hint_env.len();
                                this.push_pat_hint_bindings(pat, sty, "");
                                if let Some(b) = blk_opt {
                                    push_block_lets(this, b);
                                }
                                let t = this.quick_infer_expr_ty_ex(&es[slot], true);
                                this.hint_env.truncate(mark);
                                if let Some(t) = t {
                                    direct_ty = Some(t);
                                    break;
                                }
                            }
                            if let Some(dt) = direct_ty {
                                slot_tys.push(dt);
                                continue;
                            }
                            let mut sub_egid: Option<GenericTypeId> = None;
                            let mut sub_inf_t: BTreeMap<String, TypeId> = BTreeMap::new();
                            let mut sub_inf_c: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
                            for &&(_, _, _, pat, blk_opt, es) in &matching {
                                let mark = this.hint_env.len();
                                this.push_pat_hint_bindings(pat, sty, "");
                                if let Some(b) = blk_opt {
                                    push_block_lets(this, b);
                                }
                                if let ExprKind::Call {
                                    callee,
                                    args: cargs,
                                } = &es[slot].kind
                                    && cargs.len() == 1
                                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                    && __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && let Some((segid, svidx)) = this
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, this.mod_id)
                                    && sub_egid.is_none_or(|g| g == segid)
                                {
                                    let stpl = this.sema.generic_types[segid.0 as usize].clone();
                                    if stpl.generics.len() == 2
                                        && let GenericTypeKind::Enum(sed) = &stpl.kind
                                        && let StructKind::Tuple(sfte) = &sed.variants[svidx].kind
                                        && sfte.len() == 1
                                        && let Some(saty) =
                                            this.quick_infer_expr_ty_ex(&cargs[0], true)
                                    {
                                        sub_egid = Some(segid);
                                        this.sema.unify_type_expr(
                                            &sfte[0].ty,
                                            saty,
                                            &stpl.generics,
                                            &mut sub_inf_t,
                                            &mut sub_inf_c,
                                            stpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                                this.hint_env.truncate(mark);
                            }
                            if let Some(segid) = sub_egid
                                && sub_inf_t.len() == 2
                                && let stpl = &this.sema.generic_types[segid.0 as usize]
                                && let (GenericParam::Type(__tp), GenericParam::Type(__tp1)) =
                                    (&stpl.generics[0], &stpl.generics[1])
                                && let TypeGenericParam { name: sg1, .. } = __tp1.as_ref()
                                && let TypeGenericParam { name: sg0, .. } = __tp.as_ref()
                                && let (Some(&st0), Some(&st1)) =
                                    (sub_inf_t.get(sg0.as_str()), sub_inf_t.get(sg1.as_str()))
                                && let Ok(sub_ty) = this.sema.instantiate_generic_type_mono(
                                    segid,
                                    vec![MonoArg::Type(st0), MonoArg::Type(st1)],
                                    span,
                                )
                            {
                                slot_tys.push(sub_ty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            let tup_ty = this.sema.types.intern_tuple(slot_tys);
                            let tpl = this.sema.generic_types[egid.0 as usize].clone();
                            this.sema.unify_type_expr(
                                &matching[0].2,
                                tup_ty,
                                &tpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                }
                if inf_types.len() < 2 && !never_unifies.is_empty() {
                    let tpl = this.sema.generic_types[egid.0 as usize].clone();
                    for (negid, fte) in never_unifies {
                        if negid == egid {
                            this.sema.unify_type_expr_allow_never(
                                &fte,
                                TY_NEVER,
                                &tpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                }
                if inf_types.len() == 1
                    && Some(egid) == this.sema.core_result_gid()
                    && let Some((g0, g1)) = match (
                        &this.sema.generic_types[egid.0 as usize].generics[0],
                        &this.sema.generic_types[egid.0 as usize].generics[1],
                    ) {
                        (GenericParam::Type(__tp), GenericParam::Type(__tp2)) => {
                            let TypeGenericParam { name: g1, .. } = __tp2.as_ref();
                            let TypeGenericParam { name: g0, .. } = __tp.as_ref();
                            Some((g0.clone(), g1.clone()))
                        }
                        _ => None,
                    }
                {
                    if !inf_types.contains_key(g0.as_str())
                        && let Some(ok_t) = this.try_ok_hint.or(this.provisional_result_ok)
                    {
                        inf_types.insert(g0, ok_t);
                    } else if let Some(&ok_t) = inf_types.get(g0.as_str())
                        && !inf_types.contains_key(g1.as_str())
                    {
                        let arm_methods: Vec<&str> = items
                            .iter()
                            .filter_map(|&(_, _, expr_item)| match &expr_item.kind {
                                ExprKind::MethodCall(__mc) => Some(__mc.method.as_str()),
                                _ => None,
                            })
                            .collect();
                        if !arm_methods.is_empty() {
                            let mut in_scope_tids: Vec<TraitId> = Vec::new();
                            let mut cur_m = Some(this.mod_id);
                            while let Some(mid) = cur_m {
                                for &tid in this.sema.modules[mid].traits.values() {
                                    if !in_scope_tids.contains(&tid) {
                                        in_scope_tids.push(tid);
                                    }
                                }
                                cur_m = this.sema.modules[mid].parent;
                            }
                            'ctx_tr: for tid in in_scope_tids {
                                let tr = this.sema.traits[tid.0 as usize].clone();
                                for it in &tr.decl.items {
                                    if let TraitItem::Fn(fd) = it
                                        && arm_methods.contains(&fd.name.as_str())
                                        && let Some(ref ret_te) = fd.ret
                                    {
                                        let (exp_mod, exp_ret) = this
                                            .expand_type_alias_for_unify(tr.mod_id, ret_te.clone());
                                        if let TypeExprKind::Path { segs, args: rargs } =
                                            &exp_ret.kind
                                            && rargs.len() == 2
                                            && let GenericArg::Type(err_te) = &rargs[1]
                                            && this
                                                .sema
                                                .resolve_generic_type_path(segs, exp_mod)
                                                .map(|g| this.unwrap_generic_type_alias(g))
                                                == Some(egid)
                                            && let Ok(err_t) =
                                                this.sema.resolve_type(err_te, exp_mod, None)
                                        {
                                            inf_types.insert(g1, err_t);
                                            break 'ctx_tr;
                                        }
                                    }
                                }
                            }
                            let _ = ok_t;
                        }
                    }
                }
                if inf_types.len() == 1
                    && Some(egid) != this.sema.core_result_gid()
                    && let Some(fut_tid) = this.sema.core_future_trait_id()
                    && let Some((g0, g1)) = match (
                        &this.sema.generic_types[egid.0 as usize].generics[0],
                        &this.sema.generic_types[egid.0 as usize].generics[1],
                    ) {
                        (GenericParam::Type(__tp), GenericParam::Type(__tp3)) => {
                            let TypeGenericParam { name: g1, .. } = __tp3.as_ref();
                            let TypeGenericParam { name: g0, .. } = __tp.as_ref();
                            Some((g0.clone(), g1.clone()))
                        }
                        _ => None,
                    }
                {
                    let (known_ty, missing_name) = if let Some(&t0) = inf_types.get(g0.as_str()) {
                        (Some(t0), g1.as_str())
                    } else if let Some(&t1) = inf_types.get(g1.as_str()) {
                        (Some(t1), g0.as_str())
                    } else {
                        (None, "")
                    };
                    if let Some(kty) = known_ty
                        && let Some(fut_out) = this
                            .sema
                            .async_futures
                            .get(&kty)
                            .map(|af| af.output_ty)
                            .or_else(|| this.sema.resolve_assoc_type(kty, Some(fut_tid), "Output"))
                    {
                        for &(_, _, expr_item) in items {
                            if let ExprKind::Call { callee, args } = &expr_item.kind
                                && args.len() == 1
                                && let ExprKind::Call {
                                    callee: inner_c,
                                    args: inner_a,
                                } = &args[0].kind
                                && inner_a.is_empty()
                                && let ExprKind::Path {
                                    segs: isegs,
                                    args: __pa,
                                } = &inner_c.kind
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && let Some(gfid) =
                                    this.sema.resolve_generic_fn_path(isegs, this.mod_id)
                            {
                                let gf = this.sema.generic_fns[gfid.0 as usize].clone();
                                if gf.decl.generics.len() == 1
                                    && gf.decl.params.is_empty()
                                    && let Some(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: rsegs,
                                                args: rargs,
                                            },
                                        ..
                                    }) = &gf.decl.ret
                                    && rargs.len() == 1
                                    && let Some(rgid) =
                                        this.sema.resolve_generic_type_path(rsegs, gf.mod_id)
                                    && let Ok(fut_ty) = this.sema.instantiate_generic_type_mono(
                                        rgid,
                                        vec![MonoArg::Type(fut_out)],
                                        expr_item.span,
                                    )
                                {
                                    let _ = callee;
                                    inf_types.insert(String::from(missing_name), fut_ty);
                                    break;
                                }
                            }
                        }
                    }
                }
                if inf_types.len() != 2 {
                    return None;
                }
                let tpl = &this.sema.generic_types[egid.0 as usize];
                if let (GenericParam::Type(__tp), GenericParam::Type(__tp4)) =
                    (&tpl.generics[0], &tpl.generics[1])
                    && let TypeGenericParam { name: g1, .. } = __tp4.as_ref()
                    && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                    && let (Some(&t0), Some(&t1)) =
                        (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                {
                    this.sema
                        .instantiate_generic_type_mono(
                            egid,
                            vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                            span,
                        )
                        .ok()
                } else {
                    None
                }
            };
            fn collect_match_arm_exprs<'b>(
                pat: &'b Pat,
                blk_opt: Option<&'b Block>,
                e: &'b Expr,
                is_inferring_ret: bool,
                out: &mut Vec<(&'b Pat, Option<&'b Block>, &'b Expr)>,
                depth: usize,
            ) {
                if depth >= 4 {
                    out.push((pat, blk_opt, e));
                    return;
                }
                match &e.kind {
                    ExprKind::Block { block, .. } => {
                        if let Some(t) = block.tail.as_deref() {
                            collect_match_arm_exprs(
                                pat,
                                Some(block),
                                t,
                                is_inferring_ret,
                                out,
                                depth + 1,
                            );
                        } else if is_inferring_ret
                            && let Some(Stmt {
                                kind: StmtKind::Expr { expr: last_e, .. },
                                ..
                            }) = block.stmts.last()
                            && let ExprKind::Return { value: Some(rv) } = &last_e.kind
                        {
                            out.push((pat, Some(block), rv.as_ref()));
                        }
                    }
                    ExprKind::Match {
                        arms: inner_arms, ..
                    } => {
                        for ia in inner_arms {
                            collect_match_arm_exprs(
                                pat,
                                blk_opt,
                                &ia.body,
                                is_inferring_ret,
                                out,
                                depth + 1,
                            );
                        }
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr: Some(ee),
                        ..
                    } => {
                        if let Some(t) = then_blk.tail.as_deref() {
                            collect_match_arm_exprs(
                                pat,
                                Some(then_blk),
                                t,
                                is_inferring_ret,
                                out,
                                depth + 1,
                            );
                        }
                        collect_match_arm_exprs(pat, blk_opt, ee, is_inferring_ret, out, depth + 1);
                    }
                    ExprKind::IfLet(__il)
                        if let IfLetExpr {
                            then_blk,
                            else_expr: Some(ee),
                            ..
                        } = __il.as_ref() =>
                    {
                        if let Some(t) = then_blk.tail.as_deref() {
                            collect_match_arm_exprs(
                                pat,
                                Some(then_blk),
                                t,
                                is_inferring_ret,
                                out,
                                depth + 1,
                            );
                        }
                        collect_match_arm_exprs(pat, blk_opt, ee, is_inferring_ret, out, depth + 1);
                    }
                    ExprKind::Return { value: Some(rv) } if is_inferring_ret => {
                        out.push((pat, blk_opt, rv.as_ref()));
                    }
                    ExprKind::Return { .. }
                    | ExprKind::Break { .. }
                    | ExprKind::Continue { .. } => {}
                    _ => out.push((pat, blk_opt, e)),
                }
            }
            let mut unwrapped_arms: Vec<(&Pat, Option<&Block>, &Expr)> = Vec::new();
            for a in arms {
                collect_match_arm_exprs(
                    &a.pat,
                    None,
                    &a.body,
                    self.is_inferring_ret,
                    &mut unwrapped_arms,
                    0,
                );
            }
            res_ty = combine_2param_exprs(self, &unwrapped_arms)
                .or_else(|| {
                    // Combine 1-param enum wrappers around 2-param enums across arms,
                    // e.g. `Some(Ok(a))` + `Some(Err(e))` + `None` -> `Option<Result<A, E>>`
                    // or `Poll::Ready(Ok(v))` + `Poll::Pending` + `Poll::Ready(Err(e))`.
                    type WrappedArm<'b> = (&'b Pat, Option<&'b Block>, &'b Expr);
                    let mut wrapped_by_vidx: BTreeMap<usize, Vec<WrappedArm<'_>>> = BTreeMap::new();
                    let mut outer_egid: Option<GenericTypeId> = None;
                    let mut all_ok = !unwrapped_arms.is_empty();
                    for &(p, b, e) in &unwrapped_arms {
                        if is_bare_none_path(e)
                            && let Some(opt_gid) = self.sema.core_option_gid()
                            && outer_egid.is_none_or(|g| g == opt_gid)
                        {
                            outer_egid = Some(opt_gid);
                            continue;
                        }
                        if let ExprKind::Path { segs, args: __pa } = &e.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some((egid, vidx)) = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                            && outer_egid.is_none_or(|g| g == egid)
                        {
                            let tpl = &self.sema.generic_types[egid.0 as usize];
                            if tpl.generics.len() == 1
                                && let GenericTypeKind::Enum(ed) = &tpl.kind
                                && matches!(ed.variants[vidx].kind, StructKind::Unit)
                            {
                                outer_egid = Some(egid);
                                continue;
                            }
                        }
                        if let ExprKind::Call { callee, args } = &e.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some((egid, vidx)) = self
                                .sema
                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                            && outer_egid.is_none_or(|g| g == egid)
                        {
                            let tpl = &self.sema.generic_types[egid.0 as usize];
                            if tpl.generics.len() == 1
                                && let GenericTypeKind::Enum(ed) = &tpl.kind
                                && let StructKind::Tuple(fs) = &ed.variants[vidx].kind
                                && fs.len() == 1
                            {
                                outer_egid = Some(egid);
                                wrapped_by_vidx
                                    .entry(vidx)
                                    .or_default()
                                    .push((p, b, &args[0]));
                                continue;
                            }
                        }
                        all_ok = false;
                        break;
                    }
                    if all_ok
                        && !wrapped_by_vidx.is_empty()
                        && let Some(egid) = outer_egid
                    {
                        let tpl = self.sema.generic_types[egid.0 as usize].clone();
                        if let GenericTypeKind::Enum(ed) = &tpl.kind
                            && let Some(GenericParam::Type(__tp)) = tpl.generics.first()
                            && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                        {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            for (vidx, group) in &wrapped_by_vidx {
                                let StructKind::Tuple(fs) = &ed.variants[*vidx].kind else {
                                    continue;
                                };
                                if fs.len() != 1 {
                                    continue;
                                }
                                let inner_opt = combine_2param_exprs(self, group).or_else(|| {
                                    for &(p, b, arg) in group {
                                        let mark = self.hint_env.len();
                                        self.push_pat_hint_bindings(p, sty, "");
                                        if let Some(blk) = b {
                                            for st in &blk.stmts {
                                                if let StmtKind::Let(__ls) = &st.kind
                                                    && let LetStmt { pat, ty, init, .. } =
                                                        __ls.as_ref()
                                                {
                                                    let bty = ty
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
                                                            init.as_ref().and_then(|ie| {
                                                                self.quick_infer_expr_ty(ie)
                                                            })
                                                        });
                                                    if let Some(bt) = bty {
                                                        self.push_pat_hint_bindings(pat, bt, "");
                                                    } else {
                                                        self.push_pat_shadow_none(pat, "");
                                                    }
                                                }
                                            }
                                        }
                                        let r = self.quick_infer_expr_ty(arg);
                                        self.hint_env.truncate(mark);
                                        if let Some(rt) = r
                                            && rt != TY_NEVER
                                        {
                                            return Some(rt);
                                        }
                                    }
                                    None
                                });
                                if let Some(inner_res) = inner_opt {
                                    self.sema.unify_type_expr(
                                        &fs[0].ty,
                                        inner_res,
                                        &tpl.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            inf_t.get(g0.as_str()).copied().and_then(|t0| {
                                self.sema
                                    .instantiate_generic_type_mono(
                                        egid,
                                        vec![MonoArg::Type(t0)],
                                        span,
                                    )
                                    .ok()
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .or_else(|| self.infer_collect_vs_empty_match_ty(&unwrapped_arms, sty, span));
            if res_ty.is_none()
                && let Some(tup_len) = unwrapped_arms.iter().find_map(|(_, _, e)| {
                    if let ExprKind::Tuple(es) = &e.kind {
                        Some(es.len())
                    } else {
                        None
                    }
                })
                && tup_len >= 2
                && unwrapped_arms
                    .iter()
                    .all(|(_, _, e)| matches!(&e.kind, ExprKind::Tuple(es) if es.len() == tup_len))
            {
                let mut elem_tys = Vec::with_capacity(tup_len);
                let mut all_ok = true;
                for idx in 0..tup_len {
                    let col: Vec<(&Pat, Option<&Block>, &Expr)> = unwrapped_arms
                        .iter()
                        .map(|&(p, b, e)| {
                            let ExprKind::Tuple(es) = &e.kind else {
                                unreachable!()
                            };
                            (p, b, &es[idx])
                        })
                        .collect();
                    let ety = col
                        .iter()
                        .find_map(|&(p, b, e)| {
                            if is_untyped_arm_expr(e) {
                                return None;
                            }
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(p, sty, "");
                            if let Some(blk) = b {
                                push_block_lets(self, blk);
                            }
                            let t = self.quick_infer_expr_ty(e);
                            self.hint_env.truncate(mark);
                            t
                        })
                        .or_else(|| combine_2param_exprs(self, &col))
                        .or_else(|| self.infer_collect_vs_empty_match_ty(&col, sty, span));
                    if let Some(mut t) = ety {
                        if let TypeKind::Ref {
                            mutable: true,
                            inner,
                        } = *self.sema.types.get(t)
                            && col.iter().any(|(_, _, ce)| {
                                matches!(
                                    ce.kind,
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf,
                                        ..
                                    }
                                )
                            })
                        {
                            t = self.sema.types.intern_ref(false, inner);
                        }
                        elem_tys.push(t);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    res_ty = Some(self.sema.types.intern_tuple(elem_tys));
                }
            }
        }
        // In `-> Result<impl Trait, Error>` functions, infer `Ok(v)` arm type
        // before checking an earlier `None => Err(...)` arm.
        if res_ty.is_none()
            && let Some((pr_mod, pr, pr_subst)) = self.partial_rpit_ret.clone()
            && let TypeExprKind::Path { segs, args } = &pr.kind
            && segs.last().map(String::as_str) == Some("Result")
            && args.len() == 2
            && let GenericArg::Type(err_te) = &args[1]
            && !type_expr_has_infer(err_te)
            && let Ok(err_ty) = {
                if let Some(sub) = pr_subst {
                    self.sema.push_subst(sub);
                    let r = self.sema.resolve_type(err_te, pr_mod, self.self_ty);
                    self.sema.pop_subst();
                    r
                } else {
                    self.sema.resolve_type(err_te, pr_mod, self.self_ty)
                }
            }
            && let Some(res_gid) = self.sema.core_result_gid()
        {
            let ok_arm_ty = arms.iter().find_map(|a| {
                if let ExprKind::Call {
                    callee,
                    args: cargs,
                } = &a.body.kind
                    && cargs.len() == 1
                    && let ExprKind::Path { segs: csegs, .. } = &callee.kind
                    && csegs.last().map(String::as_str) == Some("Ok")
                {
                    self.quick_infer_expr_ty(&cargs[0])
                } else {
                    None
                }
            });
            if let Some(ok_ty) = ok_arm_ty
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                    span,
                )
            {
                res_ty = Some(rt);
            }
        }
        fn is_deferred_err_arm(body: &Expr) -> bool {
            match &body.kind {
                ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("None") => {
                    true
                }
                ExprKind::Call {
                    callee,
                    args: cargs,
                } if cargs.len() == 1 => {
                    matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. }
                            if segs.last().map(String::as_str) == Some("Err")
                    )
                }
                ExprKind::Tuple(es) => es.iter().any(is_deferred_err_arm),
                ExprKind::Block { block, .. } => {
                    block.tail.as_deref().is_some_and(is_deferred_err_arm)
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                        && method == "then"
                        && args.len() == 1 =>
                {
                    matches!(
                        &args[0].kind,
                        ExprKind::Closure { body, .. } if is_deferred_err_arm(body)
                    )
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                        && method == "then_some"
                        && args.len() == 1 =>
                {
                    is_deferred_err_arm(&args[0])
                }
                _ => false,
            }
        }
        fn is_deferred_ok_arm(body: &Expr) -> bool {
            match &body.kind {
                ExprKind::Call {
                    callee,
                    args: cargs,
                } if cargs.len() == 1 => {
                    matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. }
                            if segs.last().map(String::as_str) == Some("Ok")
                    )
                }
                ExprKind::Tuple(es) => es.iter().any(is_deferred_ok_arm),
                ExprKind::Block { block, .. } => {
                    block.tail.as_deref().is_some_and(is_deferred_ok_arm)
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                        && method == "then"
                        && args.len() == 1 =>
                {
                    matches!(
                        &args[0].kind,
                        ExprKind::Closure { body, .. } if is_deferred_ok_arm(body)
                    )
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                        && method == "then_some"
                        && args.len() == 1 =>
                {
                    is_deferred_ok_arm(&args[0])
                }
                _ => false,
            }
        }
        fn is_fully_untyped_arm_expr(e: &Expr) -> bool {
            if is_untyped_int_expr(e) || is_untyped_float_expr(e) || is_bare_none_path(e) {
                return true;
            }
            match &e.kind {
                ExprKind::Tuple(es) => !es.is_empty() && es.iter().all(is_fully_untyped_arm_expr),
                ExprKind::Block { block, .. } => {
                    block.tail.as_deref().is_some_and(is_fully_untyped_arm_expr)
                }
                ExprKind::Call { callee, args } if args.len() == 1 => {
                    matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. }
                            if matches!(
                                segs.last().map(String::as_str),
                                Some("Some" | "Ok" | "Err")
                            )
                    ) && is_fully_untyped_arm_expr(&args[0])
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                        && method == "then_some"
                        && args.len() == 1 =>
                {
                    is_fully_untyped_arm_expr(&args[0])
                }
                _ => false,
            }
        }
        let mut arm_order: Vec<usize> = (0..arms.len()).collect();
        if res_ty.is_none() {
            let prio: Vec<u8> = arms
                .iter()
                .map(|a| {
                    if is_bare_none_path(&a.body) {
                        5u8
                    } else if is_deferred_err_arm(&a.body) || {
                        let mut tail_e = &a.body;
                        while let ExprKind::Block { block, .. } = &tail_e.kind {
                            if let Some(t) = block.tail.as_deref() {
                                tail_e = t;
                            } else {
                                break;
                            }
                        }
                        matches!(
                            &tail_e.kind,
                            ExprKind::MethodCall(__mc)
                                if { let MethodCallExpr { method, ty_args, args, .. } = __mc.as_ref(); matches!(method.as_str(), "collect" | "into" | "try_into")
                                    && ty_args.is_empty()
                                    && args.is_empty() })
                    } {
                        4u8
                    } else if is_deferred_ok_arm(&a.body)
                        || {
                            let mut tail_e = &a.body;
                            while let ExprKind::Block { block, .. } = &tail_e.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    tail_e = t;
                                } else {
                                    break;
                                }
                            }
                            let variant_segs_opt = match &tail_e.kind {
                                ExprKind::Call { callee, .. } => match &callee.kind {
                                    ExprKind::Path { segs, args }
                                        if args.parent_ty_args().is_empty()
                                            && args.ty_args().is_empty() =>
                                    {
                                        Some(segs.as_slice())
                                    }
                                    _ => None,
                                },
                                ExprKind::Path { segs, args }
                                    if args.parent_ty_args().is_empty()
                                        && args.ty_args().is_empty() =>
                                {
                                    Some(segs.as_slice())
                                }
                                _ => None,
                            };
                            variant_segs_opt.is_some_and(|segs| {
                                let Some((raw_gid, vidx)) =
                                    self.sema.resolve_generic_enum_variant_path(segs, self.mod_id)
                                else {
                                    return false;
                                };
                                let gid = self.sema.unwrap_generic_type_alias(raw_gid);
                                let tpl = &self.sema.generic_types[gid.0 as usize];
                                let GenericTypeKind::Enum(ed) = &tpl.kind else {
                                    return false;
                                };
                                let Some(v) = ed.variants.get(vidx) else {
                                    return false;
                                };
                                tpl.generics.iter().any(|gp| {
                                    let GenericParam::Type(tp) = gp else {
                                        return false;
                                    };
                                    if tp.default.is_some() {
                                        return false;
                                    }
                                    match &v.kind {
                                        StructKind::Unit => true,
                                        StructKind::Tuple(fs) => !fs.iter().any(|f| {
                                            super::super::ast_util::type_expr_mentions_ident(
                                                &f.ty, &tp.name,
                                            )
                                        }),
                                        StructKind::Named(fs) => !fs.iter().any(|f| {
                                            super::super::ast_util::type_expr_mentions_ident(
                                                &f.ty, &tp.name,
                                            )
                                        }),
                                    }
                                })
                            })
                        }
                        || (self.expr_has_unbound_generic_ret(&a.body)
                            && !matches!(
                                &a.body.kind,
                                ExprKind::MethodCall(__mc)
                                    if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); matches!(method.as_str(), "map_or" | "map_or_else")
                                        && args.len() == 2 }))
                    {
                        3u8
                    } else if is_fully_untyped_arm_expr(&a.body) {
                        2u8
                    } else if is_untyped_arm_expr(&a.body) {
                        1u8
                    } else {
                        0u8
                    }
                })
                .collect();
            if prio.iter().any(|&p| p > 0) {
                arm_order.sort_by_key(|&i| prio[i]);
            }
        }
        let uninit_before = self.uninit_locals.clone();
        let mut uninit_merged: Option<alloc::collections::BTreeSet<LocalId>> = None;
        let mut hir_arms_slots: Vec<Option<HirMatchArm>> = vec![None; arms.len()];
        let mut handled_complementary_enum = false;
        if res_ty.is_none() && arms.len() >= 2 {
            let mut common_egid: Option<GenericTypeId> = None;
            let mut arm_specs: Vec<(usize, &Expr, Span, bool)> = Vec::with_capacity(arms.len());
            let mut all_match = true;
            for arm in arms {
                let mut abody = &arm.body;
                while let ExprKind::Block { block, .. } = &abody.kind {
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref()
                    {
                        abody = t;
                    } else {
                        break;
                    }
                }
                let is_zero_arg_fut_ctor =
                    |sema: &crate::rust::sema::Sema, mid: usize, e: &Expr| -> bool {
                        if let ExprKind::Call {
                            callee: ic,
                            args: ia,
                        } = &e.kind
                            && ia.is_empty()
                            && let ExprKind::Path {
                                segs: isegs,
                                args: __pa,
                            } = &ic.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some(gfid) = sema.resolve_generic_fn_path(isegs, mid)
                        {
                            let gf = &sema.generic_fns[gfid.0 as usize];
                            gf.decl.generics.len() == 1 && gf.decl.params.is_empty()
                        } else {
                            false
                        }
                    };
                if let ExprKind::Call {
                    callee,
                    args: cargs,
                } = &abody.kind
                    && cargs.len() == 1
                    && {
                        let is_fut = is_zero_arg_fut_ctor(self.sema, self.mod_id, &cargs[0]);
                        is_fut
                            || (!self.expr_has_unbound_generic_ret(&cargs[0])
                                && !expr_needs_inference_hint(&cargs[0]))
                    }
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some((egid, vidx)) = self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                    && common_egid.is_none_or(|g| g == egid)
                    && {
                        let tpl = &self.sema.generic_types[egid.0 as usize];
                        tpl.generics.len() == 2
                            && matches!(
                                &tpl.kind,
                                GenericTypeKind::Enum(ed)
                                    if matches!(&ed.variants[vidx].kind, StructKind::Tuple(fs) if fs.len() == 1)
                            )
                    }
                {
                    common_egid = Some(egid);
                    let is_fut = is_zero_arg_fut_ctor(self.sema, self.mod_id, &cargs[0]);
                    arm_specs.push((vidx, &cargs[0], abody.span, is_fut));
                } else {
                    all_match = false;
                    break;
                }
            }
            let distinct_variants = arm_specs
                .iter()
                .map(|(v, _, _, _)| *v)
                .collect::<alloc::collections::BTreeSet<_>>()
                .len();
            let has_concrete_arm = arm_specs.iter().any(|&(_, _, _, is_fut)| !is_fut);
            if all_match
                && has_concrete_arm
                && distinct_variants >= 2
                && let Some(egid) = common_egid
                && {
                    let tpl = &self.sema.generic_types[egid.0 as usize];
                    if let (
                        GenericParam::Type(__tp),
                        GenericParam::Type(__tp5),
                        GenericTypeKind::Enum(ed),
                    ) = (&tpl.generics[0], &tpl.generics[1], &tpl.kind)
                        && let TypeGenericParam { name: g1, .. } = __tp5.as_ref()
                        && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                    {
                        let covers_g = |gname: &str| {
                            arm_specs.iter().any(|&(vidx, _, _, _)| {
                                matches!(
                                    &ed.variants[vidx].kind,
                                    StructKind::Tuple(fs)
                                        if fs.len() == 1
                                            && super::super::ast_util::type_expr_mentions_ident(
                                                &fs[0].ty, gname,
                                            )
                                )
                            })
                        };
                        covers_g(g0) && covers_g(g1)
                    } else {
                        false
                    }
                }
            {
                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                let mut checked_parts = Vec::with_capacity(arms.len());
                let mut spec_order: Vec<usize> = (0..arm_specs.len()).collect();
                spec_order.sort_by_key(|&idx| usize::from(arm_specs[idx].3));
                let fut_tid = self.sema.core_future_trait_id();
                let mut known_fut_out: Option<TypeId> = None;
                for arm_idx in spec_order {
                    let (vidx, arg_expr, body_span, is_fut_ctor) = arm_specs[arm_idx];
                    let arm = &arms[arm_idx];
                    self.uninit_locals = uninit_before.clone();
                    self.push_scope();
                    let hpat = self.check_pat(&arm.pat, sty)?;
                    let hguard = match &arm.guard {
                        Some(g) => {
                            let hg = self.check_expr(g, Some(TY_BOOL))?;
                            if hg.ty != TY_BOOL && hg.ty != TY_NEVER {
                                self.pop_scope();
                                return Err(RustError::new(
                                    Phase::Sema,
                                    g.span,
                                    "match guard must have type `bool`",
                                ));
                            }
                            Some(hg)
                        }
                        None => None,
                    };
                    let prev_afo = self.arg_future_output;
                    if is_fut_ctor
                        && self.arg_future_output.is_none()
                        && let Some(fo) = known_fut_out
                    {
                        self.arg_future_output = Some(fo);
                    }
                    let harg_res = self.check_expr(arg_expr, None);
                    self.arg_future_output = prev_afo;
                    let harg = harg_res?;
                    if !is_fut_ctor && known_fut_out.is_none() {
                        known_fut_out = self
                            .sema
                            .async_futures
                            .get(&harg.ty)
                            .map(|af| af.output_ty)
                            .or_else(|| {
                                fut_tid.and_then(|ft| {
                                    self.sema.resolve_assoc_type(harg.ty, Some(ft), "Output")
                                })
                            });
                    }
                    self.pop_scope();
                    let arm_uninit = self.uninit_locals.clone();
                    uninit_merged = Some(match uninit_merged {
                        None => arm_uninit,
                        Some(mut prev) => {
                            prev.retain(|id| arm_uninit.contains(id));
                            prev
                        }
                    });
                    if let GenericTypeKind::Enum(ed) = &tpl.kind
                        && let StructKind::Tuple(fs) = &ed.variants[vidx].kind
                        && let Some(ft) = fs.first()
                    {
                        self.sema.unify_type_expr(
                            &ft.ty,
                            harg.ty,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                    checked_parts.push((arm_idx, hpat, hguard, vidx, harg, body_span));
                }
                if let (GenericParam::Type(__tp), GenericParam::Type(__tp6)) =
                    (&tpl.generics[0], &tpl.generics[1])
                    && let TypeGenericParam { name: g1, .. } = __tp6.as_ref()
                    && let TypeGenericParam { name: g0, .. } = __tp.as_ref()
                    && let (Some(&t0), Some(&t1)) =
                        (inf_types.get(g0.as_str()), inf_types.get(g1.as_str()))
                {
                    let enum_ty = self.sema.instantiate_generic_type_mono(
                        egid,
                        vec![MonoArg::Type(t0), MonoArg::Type(t1)],
                        span,
                    )?;
                    let et = match self.sema.types.get(enum_ty).clone() {
                        TypeKind::Enum(et) => et,
                        _ => unreachable!(),
                    };
                    for (arm_idx, hpat, hguard, vidx, harg, body_span) in checked_parts {
                        let v = &et.variants[vidx];
                        let coerced = self.coerce_expr(harg, v.fields[0].ty)?;
                        hir_arms_slots[arm_idx] = Some(HirMatchArm {
                            pat: hpat,
                            guard: hguard,
                            body: HirExpr {
                                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                    variant_idx: vidx,
                                    discriminant: v.discriminant,
                                    fields: vec![(0, coerced)],
                                })),
                                ty: enum_ty,
                                span: body_span,
                            },
                            span: arms[arm_idx].span,
                        });
                    }
                    res_ty = Some(enum_ty);
                    handled_complementary_enum = true;
                }
            }
        }
        if !handled_complementary_enum && res_ty.is_none() && arms.len() >= 2 {
            fn is_div_arm(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Return { .. }
                    | ExprKind::Break { value: None, .. }
                    | ExprKind::Continue { .. }
                    | ExprKind::Panic(_) => true,
                    ExprKind::Block { block, .. } => {
                        if let Some(t) = block.tail.as_deref() {
                            is_div_arm(t)
                        } else {
                            block.stmts.last().is_some_and(|st| {
                                matches!(&st.kind, StmtKind::Expr { expr, .. } if is_div_arm(expr))
                            })
                        }
                    }
                    _ => false,
                }
            }
            fn peel_arm_body(mut e: &Expr) -> &Expr {
                while let ExprKind::Block { block, .. } = &e.kind {
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref()
                    {
                        e = t;
                    } else {
                        break;
                    }
                }
                e
            }
            let mut tup_len_opt: Option<usize> = None;
            let mut all_tup_or_div = true;
            let mut any_untyped_slot = false;
            let mut peeled_bodies: Vec<(&Expr, bool)> = Vec::with_capacity(arms.len());
            for arm in arms {
                let b = peel_arm_body(&arm.body);
                if is_div_arm(b) {
                    peeled_bodies.push((b, true));
                } else if let ExprKind::Tuple(es) = &b.kind
                    && es.len() >= 2
                {
                    if let Some(prev_len) = tup_len_opt {
                        if prev_len != es.len() {
                            all_tup_or_div = false;
                            break;
                        }
                    } else {
                        tup_len_opt = Some(es.len());
                    }
                    if es.iter().any(is_untyped_arm_expr) {
                        any_untyped_slot = true;
                    }
                    peeled_bodies.push((b, false));
                } else {
                    all_tup_or_div = false;
                    break;
                }
            }
            if all_tup_or_div
                && any_untyped_slot
                && let Some(tup_len) = tup_len_opt
                && (0..tup_len).all(|slot| {
                    peeled_bodies.iter().any(|&(b, is_div)| {
                    !is_div
                        && matches!(&b.kind, ExprKind::Tuple(es) if !is_untyped_arm_expr(&es[slot]))
                })
                })
            {
                let mut slot_tys: Vec<Option<TypeId>> = vec![None; tup_len];
                let mut arm_states = Vec::with_capacity(arms.len());
                for (arm_idx, &(b, is_div)) in peeled_bodies.iter().enumerate() {
                    let arm = &arms[arm_idx];
                    self.uninit_locals = uninit_before.clone();
                    self.push_scope();
                    let hpat = self.check_pat(&arm.pat, sty)?;
                    let hguard = match &arm.guard {
                        Some(g) => {
                            let hg = self.check_expr(g, Some(TY_BOOL))?;
                            if hg.ty != TY_BOOL && hg.ty != TY_NEVER {
                                self.pop_scope();
                                return Err(RustError::new(
                                    Phase::Sema,
                                    g.span,
                                    "match guard must have type `bool`",
                                ));
                            }
                            Some(hg)
                        }
                        None => None,
                    };
                    if is_div {
                        let hbody = self.check_expr(&arm.body, None)?;
                        self.pop_scope();
                        arm_states.push((arm_idx, hpat, hguard, None, Some(hbody), b.span));
                    } else if let ExprKind::Tuple(es) = &b.kind {
                        let mut slots: Vec<Option<HirExpr>> = vec![None; tup_len];
                        for j in 0..tup_len {
                            if !is_untyped_arm_expr(&es[j]) {
                                let he = self.check_expr(&es[j], slot_tys[j])?;
                                if slot_tys[j].is_none() && he.ty != TY_NEVER {
                                    slot_tys[j] = Some(he.ty);
                                }
                                slots[j] = Some(he);
                            }
                        }
                        let saved_scope = self.scopes.pop().unwrap();
                        let arm_uninit = self.uninit_locals.clone();
                        arm_states.push((
                            arm_idx,
                            hpat,
                            hguard,
                            Some((saved_scope, arm_uninit, es.as_slice(), slots)),
                            None,
                            b.span,
                        ));
                    }
                }
                if slot_tys.iter().all(Option::is_some) {
                    let final_slot_tys: Vec<TypeId> = slot_tys.iter().map(|t| t.unwrap()).collect();
                    let tup_ty = self.sema.types.intern_tuple(final_slot_tys.clone());
                    for (arm_idx, hpat, hguard, tup_state, div_body, bspan) in arm_states {
                        if let Some(hbody) = div_body {
                            let coerced = self.coerce_expr(hbody, tup_ty)?;
                            hir_arms_slots[arm_idx] = Some(HirMatchArm {
                                pat: hpat,
                                guard: hguard,
                                body: coerced,
                                span: arms[arm_idx].span,
                            });
                        } else if let Some((saved_scope, arm_uninit, es, mut slots)) = tup_state {
                            self.uninit_locals = arm_uninit;
                            self.scopes.push(saved_scope);
                            let mut final_elems = Vec::with_capacity(tup_len);
                            for j in 0..tup_len {
                                let he = match slots[j].take() {
                                    Some(existing) => existing,
                                    None => self.check_expr(&es[j], Some(final_slot_tys[j]))?,
                                };
                                final_elems.push(self.coerce_expr(he, final_slot_tys[j])?);
                            }
                            self.pop_scope();
                            let post_uninit = self.uninit_locals.clone();
                            uninit_merged = Some(match uninit_merged {
                                None => post_uninit,
                                Some(mut prev) => {
                                    prev.retain(|id| post_uninit.contains(id));
                                    prev
                                }
                            });
                            hir_arms_slots[arm_idx] = Some(HirMatchArm {
                                pat: hpat,
                                guard: hguard,
                                body: HirExpr {
                                    kind: HirExprKind::TupleInit(final_elems),
                                    ty: tup_ty,
                                    span: bspan,
                                },
                                span: arms[arm_idx].span,
                            });
                        }
                    }
                    res_ty = Some(tup_ty);
                    handled_complementary_enum = true;
                }
            }
        }
        if !handled_complementary_enum {
            if let Some(rt) = res_ty
                && let TypeKind::Tuple(tt) = self.sema.types.get(rt).clone()
            {
                let mut downgraded = tt.elems.clone();
                let mut changed = false;
                for (slot_i, slot_ty) in downgraded.iter_mut().enumerate() {
                    if let TypeKind::Ref {
                        mutable: true,
                        inner,
                    } = *self.sema.types.get(*slot_ty)
                        && arms.iter().any(|other_arm| {
                            let mut ob = &other_arm.body;
                            while let ExprKind::Block { block, .. } = &ob.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    ob = t;
                                } else {
                                    break;
                                }
                            }
                            matches!(
                                &ob.kind,
                                ExprKind::Tuple(es)
                                    if matches!(
                                        es.get(slot_i).map(|e| &e.kind),
                                        Some(ExprKind::Unary {
                                            op: UnaryOp::AddrOf,
                                            ..
                                        })
                                    )
                            )
                        })
                    {
                        *slot_ty = self.sema.types.intern_ref(false, inner);
                        changed = true;
                    }
                }
                if changed {
                    res_ty = Some(self.sema.types.intern_tuple(downgraded));
                }
            }
            let prev_match_prov_err = self.provisional_result_err;
            let mut set_match_prov_err = false;
            if self.is_inferring_ret
                && self.inferred_ret.is_none()
                && self.provisional_result_err.is_none()
                && let Some(rt) = res_ty
                && let TypeKind::Enum(ret_et) = self.sema.types.get(rt)
                && let Some(ev) = ret_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                self.provisional_result_err = Some(ev.fields[0].ty);
                set_match_prov_err = true;
            }
            let arm_loop_res = (|| -> Result<(), RustError> {
                for arm_idx in arm_order {
                    let arm = &arms[arm_idx];
                    self.uninit_locals = uninit_before.clone();
                    self.push_scope();
                    let hpat = self.check_pat(&arm.pat, sty)?;
                    let hguard = match &arm.guard {
                        Some(g) => {
                            let hg = self.check_expr(g, Some(TY_BOOL))?;
                            if hg.ty != TY_BOOL && hg.ty != TY_NEVER {
                                self.pop_scope();
                                return Err(RustError::new(
                                    Phase::Sema,
                                    g.span,
                                    "match guard must have type `bool`",
                                ));
                            }
                            Some(hg)
                        }
                        None => None,
                    };
                    let saved_uninit_arm = self.uninit_locals.clone();
                    let saved_locals_len = self.locals.len();
                    let mut hbody = match self.check_expr(&arm.body, res_ty) {
                        Ok(h) => h,
                        Err(_)
                            if expected.is_none()
                                && let Some(rt) = res_ty
                                && let TypeKind::Ref { inner, .. } = *self.sema.types.get(rt)
                                && let TypeKind::Array { elem, .. } =
                                    *self.sema.types.get(inner) =>
                        {
                            self.uninit_locals = saved_uninit_arm;
                            self.locals.truncate(saved_locals_len);
                            let sl = self.sema.types.intern_slice(elem);
                            let sl_ref = self.sema.types.intern_ref(false, sl);
                            self.check_expr(&arm.body, Some(sl_ref))?
                        }
                        Err(e)
                            if expected.is_none()
                                && e.message.starts_with("mismatched types")
                                && let Some(rt) = res_ty
                                && matches!(self.sema.types.get(rt), TypeKind::Ref { .. }) =>
                        {
                            self.uninit_locals = saved_uninit_arm;
                            self.locals.truncate(saved_locals_len);
                            match self.check_expr(&arm.body, None) {
                                Ok(h) => h,
                                Err(_) => return Err(e),
                            }
                        }
                        Err(e) => return Err(e),
                    };
                    self.pop_scope();
                    if hbody.ty != TY_NEVER {
                        let arm_uninit = self.uninit_locals.clone();
                        uninit_merged = Some(match uninit_merged.take() {
                            None => arm_uninit,
                            Some(mut prev) => {
                                prev.retain(|id| arm_uninit.contains(id));
                                prev
                            }
                        });
                    }
                    if res_ty.is_none() && hbody.ty != TY_NEVER {
                        let mut chosen = hbody.ty;
                        if expected.is_none()
                            && let Some((_, ref ep_te, None)) = self.expected_partial_ty.clone()
                            && let Ok(lifted) = self.resolve_partial_type_expr(ep_te, chosen)
                            && lifted != chosen
                            && let Ok(coerced) = self.coerce_expr(hbody.clone(), lifted)
                        {
                            hbody = coerced;
                            chosen = lifted;
                        }
                        if let TypeKind::Tuple(tt) = self.sema.types.get(chosen).clone() {
                            let mut downgraded = tt.elems.clone();
                            let mut changed = false;
                            for (slot_i, slot_ty) in downgraded.iter_mut().enumerate() {
                                if let TypeKind::Ref {
                                    mutable: true,
                                    inner,
                                } = *self.sema.types.get(*slot_ty)
                                    && arms.iter().any(|other_arm| {
                                        let mut ob = &other_arm.body;
                                        while let ExprKind::Block { block, .. } = &ob.kind {
                                            if let Some(t) = block.tail.as_deref() {
                                                ob = t;
                                            } else {
                                                break;
                                            }
                                        }
                                        matches!(
                                            &ob.kind,
                                            ExprKind::Tuple(es)
                                                if matches!(
                                                    es.get(slot_i).map(|e| &e.kind),
                                                    Some(ExprKind::Unary {
                                                        op: UnaryOp::AddrOf,
                                                        ..
                                                    })
                                                )
                                        )
                                    })
                                {
                                    *slot_ty = self.sema.types.intern_ref(false, inner);
                                    changed = true;
                                }
                            }
                            if changed {
                                let lub_ty = self.sema.types.intern_tuple(downgraded);
                                if let Ok(coerced) = self.coerce_expr(hbody.clone(), lub_ty) {
                                    hbody = coerced;
                                    chosen = lub_ty;
                                }
                            }
                        }
                        if expected.is_none()
                            && arms.len() >= 2
                            && let Some(cinfo) = self.sema.closures.get(&chosen).cloned()
                            && cinfo.plain_fn.is_some()
                            && arms
                                .iter()
                                .any(|oa| matches!(oa.body.kind, ExprKind::Closure { .. }))
                        {
                            let fp = self.sema.types.intern_fn_ptr(FnPtrType {
                                params: cinfo.params,
                                ret: cinfo.ret,
                                is_c_abi: false,
                                is_variadic: false,
                            });
                            if let Ok(coerced) = self.coerce_expr(hbody.clone(), fp) {
                                hbody = coerced;
                                chosen = fp;
                            }
                        }
                        res_ty = Some(chosen);
                    }
                    hir_arms_slots[arm_idx] = Some(HirMatchArm {
                        pat: hpat,
                        guard: hguard,
                        body: hbody,
                        span: arm.span,
                    });
                }
                Ok(())
            })();
            if set_match_prov_err {
                self.provisional_result_err = prev_match_prov_err;
            }
            arm_loop_res?;
        }
        if let Some(merged) = uninit_merged {
            self.uninit_locals = merged;
        } else {
            self.uninit_locals = uninit_before;
        }
        hir_arms.extend(hir_arms_slots.into_iter().flatten());

        // Run Maranget exhaustiveness check!
        if let Err(witness) = check_match_exhaustive(&self.sema.types, sty, &hir_arms) {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("non-exhaustive patterns: `{witness}` not covered"),
            ));
        }

        let mut final_ty = res_ty.unwrap_or(TY_NEVER);
        if expected.is_none() {
            // LUB deref coercion across arms (e.g. `&Arc<str>` + `&str` -> `&str`).
            let needs_lub = hir_arms.iter().any(|a| {
                a.body.ty != TY_NEVER
                    && a.body.ty != final_ty
                    && self.coerce_expr(a.body.clone(), final_ty).is_err()
            });
            if needs_lub {
                for cand in hir_arms.iter().map(|a| a.body.ty) {
                    if cand != TY_NEVER
                        && cand != final_ty
                        && hir_arms.iter().all(|a| {
                            a.body.ty == TY_NEVER
                                || a.body.ty == cand
                                || self.coerce_expr(a.body.clone(), cand).is_ok()
                        })
                    {
                        final_ty = cand;
                        break;
                    }
                }
            }
        }
        let mut coerced_arms = Vec::with_capacity(hir_arms.len());
        for mut arm in hir_arms {
            arm.body = self.coerce_expr(arm.body, final_ty)?;
            coerced_arms.push(arm);
        }
        Ok(HirExpr {
            kind: HirExprKind::Match(Box::new(HirMatch {
                scrutinee: Box::new(hs),
                arms: coerced_arms,
                drop_before_else: false,
            })),
            ty: final_ty,
            span,
        })
    }
}
