//! Type-seed inference for partially-annotated `let` statements (`let x: Vec<_> = ...`).

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_partial_let_seed(
        &mut self,
        pt: &TypeExpr,
        ie: &Expr,
        pat: &Pat,
        block: &Block,
        stmt_idx: usize,
        hint_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        self
                                        .partial_type_seed_hint(pt, hint_ty)
                                        .filter(|&s| self.resolve_partial_type_expr(pt, s).is_ok())
                                        .or_else(|| self.infer_partial_collection_block_hint(pt, ie))
                                        .or_else(|| {
                                            // `let v: Vec<_> = x.into();` where `From<X> for Vec<T>` uniquely determines `T`.
                                            let ExprKind::MethodCall(__mc) = &ie.kind
                                            else {
                                                return None;
                                            }; let MethodCallExpr {
                                                receiver,
                                                method,
                                                ty_args,
                                                args,
                                                ..
                                            } = __mc.as_ref();
                                            if method != "into" || !ty_args.is_empty() || !args.is_empty() {
                                                return None;
                                            }
                                            let TypeExprKind::Path { segs, .. } = &pt.kind else {
                                                return None;
                                            };
                                            let raw_gid = self.sema.resolve_generic_type_path(segs, self.mod_id)?;
                                            let gid = self.unwrap_generic_type_alias(raw_gid);
                                            let src_ty = self.quick_infer_expr_ty(receiver)?;
                                            let from_tid = self.sema.core_trait_id("convert", "From")?;
                                            self.sema.sync_trait_impl_index();
                                            let cand_idxs = self
                                                .sema
                                                .trait_impls_by_trait
                                                .get(&from_tid)
                                                .cloned()
                                                .unwrap_or_default();
                                            let mut uniq: Option<TypeId> = None;
                                            for idx in cand_idxs {
                                                if self.sema.trait_impls[idx].trait_id != Some(from_tid) {
                                                    continue;
                                                }
                                                let imp_mod = self.sema.trait_impls[idx].mod_id;
                                                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                                                let Some((_, imp_targs)) = &block.trait_path else {
                                                    continue;
                                                };
                                                let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                                                    continue;
                                                };
                                                let matched_target = if block.generics.is_empty() {
                                                    let saved = core::mem::take(&mut self.sema.subst_stack);
                                                    let src_ok = self.sema.resolve_type(src_te, imp_mod, None).ok() == Some(src_ty);
                                                    let tgt = if src_ok {
                                                        self.sema.resolve_type(&block.target, imp_mod, None).ok()
                                                    } else {
                                                        None
                                                    };
                                                    self.sema.subst_stack = saved;
                                                    tgt.filter(|t| {
                                                        self.sema
                                                            .mono_type_origin
                                                            .get(t)
                                                            .is_some_and(|(og, _)| *og == gid)
                                                    })
                                                } else if let TypeExprKind::Path { segs: tsegs, .. } = &block.target.kind
                                                    && self.sema.resolve_generic_type_path(tsegs, imp_mod).map(|g| self.unwrap_generic_type_alias(g)) == Some(gid)
                                                {
                                                    let mut inf_t = BTreeMap::new();
                                                    let mut inf_c = BTreeMap::new();
                                                    let saved = core::mem::take(&mut self.sema.subst_stack);
                                                    self.sema.unify_type_expr(src_te, src_ty, &block.generics, &mut inf_t, &mut inf_c, imp_mod, None);
                                                    let sub = SubstEnv { types: inf_t, consts: inf_c, ..Default::default() };
                                                    self.sema.subst_stack.push(sub);
                                                    let src_ok = self.sema.resolve_type(src_te, imp_mod, None).ok() == Some(src_ty);
                                                    let tgt = if src_ok {
                                                        self.sema.resolve_type(&block.target, imp_mod, None).ok()
                                                    } else {
                                                        None
                                                    };
                                                    self.sema.subst_stack = saved;
                                                    tgt.filter(|t| {
                                                        self.sema
                                                            .mono_type_origin
                                                            .get(t)
                                                            .is_some_and(|(og, _)| *og == gid)
                                                    })
                                                } else {
                                                    None
                                                };
                                                if let Some(rt) = matched_target {
                                                    if uniq.is_some_and(|prev| prev != rt) {
                                                        return None;
                                                    }
                                                    uniq = Some(rt);
                                                }
                                            }
                                            uniq.filter(|&s| self.resolve_partial_type_expr(pt, s).is_ok())
                                        })
                                        .or_else(|| {
                                            // Standalone `&[_]` / `&mut [_]` annotation on `match` / `if`
                                            // (e.g. `let variants: &[_] = match self.variants { Some(ref v) => v, None => &[] };`).
                                            let TypeExprKind::Ref { mutable: rmut, inner } = &pt.kind
                                            else {
                                                return None;
                                            };
                                            let TypeExprKind::Slice(elem_te) = &inner.kind else {
                                                return None;
                                            };
                                            if !type_expr_has_infer(elem_te) {
                                                return None;
                                            }
                                            let peel_slice_elem = |this: &mut Self, ej: &Expr| -> Option<TypeId> {
                                                let is_empty_arr = match &ej.kind {
                                                    ExprKind::Unary {
                                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                        expr,
                                                    } => matches!(&expr.kind, ExprKind::Array(es) if es.is_empty()),
                                                    ExprKind::Array(es) => es.is_empty(),
                                                    _ => false,
                                                };
                                                if is_empty_arr {
                                                    return None;
                                                }
                                                let et = this.quick_infer_expr_ty(ej)?;
                                                let mut inner = et;
                                                while let Some(d) = this.sema.types.deref_inner(inner) {
                                                    inner = d;
                                                }
                                                let unboxed = this.sema.box_inner_ty(inner).unwrap_or(inner);
                                                let elem = this.sema.vec_elem_ty(unboxed).or_else(|| {
                                                    match this.sema.types.get(unboxed) {
                                                        TypeKind::Slice(e) => Some(*e),
                                                        TypeKind::Array { elem: e, len } if *len > 0 => Some(*e),
                                                        _ => None,
                                                    }
                                                })?;
                                                let sl = this.sema.types.intern_slice(elem);
                                                Some(this.sema.types.intern_ref(*rmut, sl))
                                            };
                                            match &ie.kind {
                                                ExprKind::Match { scrutinee, arms } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    for arm in arms {
                                                        let body_e = match &arm.body.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                match block.tail.as_deref() {
                                                                    Some(t) => t,
                                                                    None => continue,
                                                                }
                                                            }
                                                            _ => &arm.body,
                                                        };
                                                        let mark = self.hint_env.len();
                                                        if let Some(st) = sty {
                                                            self.push_pat_hint_bindings(&arm.pat, st, "");
                                                        }
                                                        let found = peel_slice_elem(self, body_e);
                                                        self.hint_env.truncate(mark);
                                                        if found.is_some() {
                                                            return found;
                                                        }
                                                    }
                                                    None
                                                }
                                                ExprKind::If { then_blk, else_expr, .. } => {
                                                    then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(|e| peel_slice_elem(self, e))
                                                        .or_else(|| {
                                                            else_expr
                                                                .as_deref()
                                                                .and_then(|e| peel_slice_elem(self, e))
                                                        })
                                                }
                                                _ => peel_slice_elem(self, ie),
                                            }
                                        })
                                        .or_else(|| {
                                            // Seed partial tuple annotations like `(_, _, &dyn Fn(...))`
                                            // or `(fn(...) -> T, _)` on `match` / `if` expressions by
                                            // resolving concrete tuple slots and filling `_` slots from arms.
                                            let TypeExprKind::Tuple(pts) = &pt.kind else {
                                                return None;
                                            };
                                            let slice_ref_partial = |t: &TypeExpr| -> Option<bool> {
                                                if let TypeExprKind::Ref { mutable, inner } = &t.kind
                                                    && let TypeExprKind::Slice(elem) = &inner.kind
                                                    && type_expr_has_infer(elem)
                                                {
                                                    Some(*mutable)
                                                } else {
                                                    None
                                                }
                                            };
                                            let mut slots: Vec<Option<TypeId>> = pts
                                                .iter()
                                                .map(|t| {
                                                    (!type_expr_has_infer(t))
                                                        .then(|| {
                                                            self.sema
                                                                .resolve_type(
                                                                    t,
                                                                    self.mod_id,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                        })
                                                        .flatten()
                                                })
                                                .collect();
                                            if !slots.iter().any(Option::is_some)
                                                && !pts.iter().any(|t| {
                                                    slice_ref_partial(t).is_some()
                                                        || matches!(t.kind, TypeExprKind::FnPtr(_))
                                                })
                                            {
                                                return None;
                                            }
                                            let fill_slot = |this: &mut Self,
                                                             pt_slot: &TypeExpr,
                                                             ej: &Expr|
                                             -> Option<TypeId> {
                                                if let TypeExprKind::FnPtr(__fp) = &pt_slot.kind && let FnPtrTypeExpr {
                                                    params: fp_params,
                                                    ret: fp_ret,
                                                    ..
                                                } = __fp.as_ref()
                                                    && let ExprKind::Closure {
                                                        params: cparams,
                                                        body: cbody,
                                                        ..
                                                    } = &ej.kind
                                                    && cparams.len() == fp_params.len()
                                                {
                                                    let cmark = this.hint_env.len();
                                                    let mut ptys: Vec<Option<TypeId>> =
                                                        Vec::with_capacity(cparams.len());
                                                    for (fp_p, cp) in
                                                        fp_params.iter().zip(cparams.iter())
                                                    {
                                                        let pty = (!type_expr_has_infer(fp_p))
                                                            .then(|| {
                                                                this.sema
                                                                    .resolve_type(
                                                                        fp_p,
                                                                        this.mod_id,
                                                                        this.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .flatten()
                                                            .or_else(|| {
                                                                cp.ty
                                                                    .as_ref()
                                                                    .filter(|t| {
                                                                        !type_expr_has_infer(t)
                                                                    })
                                                                    .and_then(|t| {
                                                                        this.sema
                                                                            .resolve_type(
                                                                                t,
                                                                                this.mod_id,
                                                                                this.self_ty,
                                                                            )
                                                                            .ok()
                                                                    })
                                                            });
                                                        if let Some(pt) = pty {
                                                            this.push_pat_hint_bindings(
                                                                &cp.pat, pt, "",
                                                            );
                                                        }
                                                        ptys.push(pty);
                                                    }
                                                    for (k, cp) in cparams.iter().enumerate() {
                                                        if ptys[k].is_none()
                                                            && let PatKind::Ident {
                                                                name: pname,
                                                                subpat: None,
                                                                ..
                                                            } = &cp.pat.kind
                                                            && let Some(inf_p) = this
                                                                .scan_expr_for_var_hint(
                                                                    pname, cbody,
                                                                )
                                                                .or_else(|| {
                                                                    if let ExprKind::Match {
                                                                        scrutinee,
                                                                        ..
                                                                    } = &cbody.kind
                                                                    {
                                                                        this.scan_expr_for_var_hint(
                                                                            pname, scrutinee,
                                                                        )
                                                                    } else {
                                                                        None
                                                                    }
                                                                })
                                                        {
                                                            this.push_pat_hint_bindings(
                                                                &cp.pat, inf_p, "",
                                                            );
                                                            ptys[k] = Some(inf_p);
                                                        }
                                                    }
                                                    let resolved_ret = fp_ret
                                                        .as_deref()
                                                        .filter(|t| !type_expr_has_infer(t))
                                                        .and_then(|t| {
                                                            this.sema
                                                                .resolve_type(
                                                                    t,
                                                                    this.mod_id,
                                                                    this.self_ty,
                                                                )
                                                                .ok()
                                                        })
                                                        .or_else(|| {
                                                            this.quick_infer_expr_ty(cbody)
                                                        })
                                                        .or_else(|| {
                                                            let mut cur = cbody.as_ref();
                                                            let mut bmark = None;
                                                            while let ExprKind::Block {
                                                                block: cb,
                                                                ..
                                                            } = &cur.kind
                                                            {
                                                                if bmark.is_none() {
                                                                    bmark =
                                                                        Some(this.hint_env.len());
                                                                }
                                                                for st in &cb.stmts {
                                                                    if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                                        pat,
                                                                        init: Some(li),
                                                                        ..
                                                                    } = __ls.as_ref()
                                                                        && let Some(lt) = this
                                                                            .quick_infer_expr_ty(li)
                                                                    {
                                                                        this.push_pat_hint_bindings(
                                                                            pat, lt, "",
                                                                        );
                                                                    }
                                                                }
                                                                if let Some(t) = cb.tail.as_deref()
                                                                {
                                                                    cur = t;
                                                                } else {
                                                                    break;
                                                                }
                                                            }
                                                            let res = if let ExprKind::Match {
                                                                scrutinee,
                                                                arms,
                                                            } = &cur.kind
                                                            {
                                                                let msty = this
                                                                    .quick_infer_expr_ty(scrutinee);
                                                                let mut egid_opt: Option<
                                                                    GenericTypeId,
                                                                > = None;
                                                                let mut inf_t = BTreeMap::new();
                                                                let mut inf_c = BTreeMap::new();
                                                                for arm in arms {
                                                                    let amark =
                                                                        this.hint_env.len();
                                                                    if let Some(st) = msty {
                                                                        this.push_pat_hint_bindings(
                                                                            &arm.pat, st, "",
                                                                        );
                                                                    }
                                                                    if let ExprKind::Call {
                                                                        callee,
                                                                        args,
                                                                    } = &arm.body.kind
                                                                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                                        && __pa.parent_ty_args().is_empty()
                                                                        && __pa.ty_args().is_empty()
                                                                        && let Some((egid, vidx)) =
                                                                            this.sema
                                                                                .resolve_generic_enum_variant_path(
                                                                                    segs,
                                                                                    this.mod_id,
                                                                                )
                                                                        && (egid_opt.is_none()
                                                                            || egid_opt
                                                                                == Some(egid))
                                                                    {
                                                                        egid_opt = Some(egid);
                                                                        let tpl = this
                                                                            .sema
                                                                            .generic_types
                                                                            [egid.0 as usize]
                                                                            .clone();
                                                                        if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                                                                            && let Some(vd) = ed.variants.get(vidx)
                                                                            && let StructKind::Tuple(tfs) = &vd.kind
                                                                            && tfs.len() == args.len()
                                                                        {
                                                                            for (vf, a) in tfs.iter().zip(args.iter()) {
                                                                                let at_opt = this.quick_infer_expr_ty(a).or_else(|| {
                                                                                    let a_segs = match &a.kind {
                                                                                        ExprKind::Path { segs, args: __pa }
                                                                                            if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() => Some(segs.as_slice()),
                                                                                        ExprKind::Call { callee, .. } => match &callee.kind {
                                                                                            ExprKind::Path { segs, args: __pa }
                                                                                                if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() => Some(segs.as_slice()),
                                                                                            _ => None,
                                                                                        },
                                                                                        _ => None,
                                                                                    };
                                                                                    let (a_egid, _) = this.sema.resolve_generic_enum_variant_path(a_segs?, this.mod_id)?;
                                                                                    ptys.iter().flatten().copied().find(|&pt| {
                                                                                        this.sema.mono_type_origin.get(&pt).is_some_and(|(og, _)| *og == a_egid)
                                                                                    })
                                                                                });
                                                                                if let Some(at) = at_opt {
                                                                                    this.sema.unify_type_expr(
                                                                                        &vf.ty,
                                                                                        at,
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
                                                                    this.hint_env.truncate(amark);
                                                                }
                                                                egid_opt.and_then(|egid| {
                                                                    let gens = this
                                                                        .sema
                                                                        .generic_types
                                                                        [egid.0 as usize]
                                                                        .generics
                                                                        .clone();
                                                                    let mut margs =
                                                                        Vec::with_capacity(gens.len());
                                                                    for gp in &gens {
                                                                        match gp {
                                                                            GenericParam::Type(__tp) => { let TypeGenericParam {
                                                                                name: gn,
                                                                                ..
                                                                            } = __tp.as_ref();
                                                                                margs.push(
                                                                                    MonoArg::Type(
                                                                                        *inf_t
                                                                                            .get(gn)?,
                                                                                    ),
                                                                                );
                                                                            }
                                                                            GenericParam::Const(__cp) => { let ConstGenericParam {
                                                                                name: gn,
                                                                                ..
                                                                            } = __cp.as_ref();
                                                                                margs.push(
                                                                                    MonoArg::Const(
                                                                                        inf_c
                                                                                            .get(gn)?
                                                                                            .0,
                                                                                    ),
                                                                                );
                                                                            }
                                                                        }
                                                                    }
                                                                    this.sema
                                                                        .instantiate_generic_type_mono(
                                                                            egid,
                                                                            margs,
                                                                            cbody.span,
                                                                        )
                                                                        .ok()
                                                                })
                                                            } else {
                                                                None
                                                            };
                                                            if let Some(bm) = bmark {
                                                                this.hint_env.truncate(bm);
                                                            }
                                                            res
                                                        });
                                                    this.hint_env.truncate(cmark);
                                                    if ptys.iter().all(Option::is_some)
                                                        && let Some(ret_t) = resolved_ret
                                                    {
                                                        return Some(
                                                            this.sema.types.intern_fn_ptr(
                                                                FnPtrType {
                                                                    params: ptys
                                                                        .into_iter()
                                                                        .flatten()
                                                                        .collect(),
                                                                    ret: ret_t,
                                                                    is_c_abi: false,
                                                                    is_variadic: false,
                                                                },
                                                            ),
                                                        );
                                                    }
                                                }
                                                if let Some(rmut) = slice_ref_partial(pt_slot) {
                                                    let is_empty_arr = match &ej.kind {
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                            expr,
                                                        } => matches!(
                                                            &expr.kind,
                                                            ExprKind::Array(es) if es.is_empty()
                                                        ),
                                                        ExprKind::Array(es) => es.is_empty(),
                                                        _ => false,
                                                    };
                                                    if is_empty_arr {
                                                        return None;
                                                    }
                                                    let et = this.quick_infer_expr_ty(ej)?;
                                                    let inner =
                                                        this.sema.types.deref_inner(et).unwrap_or(et);
                                                    let elem = this.sema.vec_elem_ty(inner).or_else(
                                                        || match this.sema.types.get(inner) {
                                                            TypeKind::Slice(e) => Some(*e),
                                                            TypeKind::Array { elem: e, len }
                                                                if *len > 0 =>
                                                            {
                                                                Some(*e)
                                                            }
                                                            _ => None,
                                                        },
                                                    )?;
                                                    let sl = this.sema.types.intern_slice(elem);
                                                    return Some(
                                                        this.sema.types.intern_ref(rmut, sl),
                                                    );
                                                }
                                                this.quick_infer_expr_ty(ej)
                                            };
                                            match &ie.kind {
                                                ExprKind::Match { scrutinee, arms } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    for arm in arms {
                                                        let body_e = match &arm.body.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                match block.tail.as_deref() {
                                                                    Some(t) => t,
                                                                    None => continue,
                                                                }
                                                            }
                                                            _ => &arm.body,
                                                        };
                                                        let ExprKind::Tuple(es) = &body_e.kind
                                                        else {
                                                            continue;
                                                        };
                                                        if es.len() != slots.len() {
                                                            continue;
                                                        }
                                                        let mark = self.hint_env.len();
                                                        if let Some(st) = sty {
                                                            self.push_pat_hint_bindings(
                                                                &arm.pat, st, "",
                                                            );
                                                        }
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none()
                                                                && let Some(et) =
                                                                    fill_slot(self, &pts[j], ej)
                                                            {
                                                                slots[j] = Some(et);
                                                            }
                                                        }
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none() {
                                                                let segs_opt = match &ej.kind {
                                                                    ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                                        && __pa.ty_args().is_empty() =>
                                                                    {
                                                                        Some(segs.as_slice())
                                                                    }
                                                                    ExprKind::Call { callee, .. } => {
                                                                        match &callee.kind {
                                                                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args()
                                                                                .is_empty()
                                                                                && __pa.ty_args()
                                                                                    .is_empty() =>
                                                                            {
                                                                                Some(
                                                                                    segs.as_slice(),
                                                                                )
                                                                            }
                                                                            _ => None,
                                                                        }
                                                                    }
                                                                    _ => None,
                                                                };
                                                                if let Some(segs) = segs_opt
                                                                    && let Some((egid, _)) = self
                                                                        .sema
                                                                        .resolve_generic_enum_variant_path(
                                                                            segs,
                                                                            self.mod_id,
                                                                        )
                                                                {
                                                                    let matched = slots
                                                                        .iter()
                                                                        .flatten()
                                                                        .find_map(|&st| {
                                                                            if let TypeKind::FnPtr(fp) =
                                                                                self.sema.types.get(st)
                                                                            {
                                                                                fp.params
                                                                                    .first()
                                                                                    .copied()
                                                                                    .filter(|&p0| {
                                                                                        self.sema
                                                                                            .mono_type_origin
                                                                                            .get(&p0)
                                                                                            .is_some_and(
                                                                                                |(og, _)| {
                                                                                                    *og == egid
                                                                                                },
                                                                                            )
                                                                                    })
                                                                            } else {
                                                                                None
                                                                            }
                                                                        });
                                                                    if let Some(mt) = matched {
                                                                        slots[j] = Some(mt);
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        self.hint_env.truncate(mark);
                                                        if slots.iter().all(Option::is_some) {
                                                            break;
                                                        }
                                                    }
                                                }
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => {
                                                    let branches: [Option<(&[Stmt], &Expr)>; 2] = [
                                                        then_blk.tail.as_deref().map(|t| {
                                                            (then_blk.stmts.as_slice(), t)
                                                        }),
                                                        else_expr.as_deref().and_then(|ee| match &ee.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                block.tail.as_deref().map(|t| {
                                                                    (block.stmts.as_slice(), t)
                                                                })
                                                            }
                                                            _ => Some((&[][..], ee)),
                                                        }),
                                                    ];
                                                    for (bstmts, body_e) in
                                                        branches.into_iter().flatten()
                                                    {
                                                        let bmark = self.hint_env.len();
                                                        for st in bstmts {
                                                            if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                                pat,
                                                                ty,
                                                                init,
                                                                ..
                                                            } = __ls.as_ref()
                                                            {
                                                                let bty = ty
                                                                    .as_ref()
                                                                    .filter(|te| {
                                                                        !type_expr_has_infer(te)
                                                                    })
                                                                    .and_then(|te| {
                                                                        self.sema
                                                                            .resolve_type(
                                                                                te,
                                                                                self.mod_id,
                                                                                self.self_ty,
                                                                            )
                                                                            .ok()
                                                                    })
                                                                    .or_else(|| {
                                                                        init.as_ref().and_then(
                                                                            |ie| {
                                                                                self.quick_infer_expr_ty(
                                                                                    ie,
                                                                                )
                                                                            },
                                                                        )
                                                                    });
                                                                if let Some(bt) = bty {
                                                                    self.push_pat_hint_bindings(
                                                                        pat, bt, "",
                                                                    );
                                                                } else {
                                                                    self.push_pat_shadow_none(
                                                                        pat, "",
                                                                    );
                                                                }
                                                            }
                                                        }
                                                        if let ExprKind::Tuple(es) = &body_e.kind
                                                            && es.len() == slots.len()
                                                        {
                                                            for (j, ej) in es.iter().enumerate() {
                                                                if slots[j].is_none()
                                                                    && let Some(et) =
                                                                        fill_slot(self, &pts[j], ej)
                                                                {
                                                                    slots[j] = Some(et);
                                                                }
                                                            }
                                                        }
                                                        self.hint_env.truncate(bmark);
                                                    }
                                                }
                                                ExprKind::IfLet(__il) => { let IfLetExpr {
                                                    pat: ilpat,
                                                    scrutinee,
                                                    then_blk,
                                                    else_expr,
                                                } = __il.as_ref();
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    let mark = self.hint_env.len();
                                                    if let Some(st) = sty {
                                                        self.push_pat_hint_bindings(ilpat, st, "");
                                                    } else {
                                                        self.push_pat_shadow_none(ilpat, "");
                                                    }
                                                    for st in &then_blk.stmts {
                                                        if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                            pat,
                                                            ty,
                                                            init,
                                                            ..
                                                        } = __ls.as_ref()
                                                        {
                                                            let bty = ty
                                                                .as_ref()
                                                                .filter(|te| {
                                                                    !type_expr_has_infer(te)
                                                                })
                                                                .and_then(|te| {
                                                                    self.sema
                                                                        .resolve_type(
                                                                            te,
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
                                                                self.push_pat_hint_bindings(
                                                                    pat, bt, "",
                                                                );
                                                            } else {
                                                                self.push_pat_shadow_none(pat, "");
                                                            }
                                                        }
                                                    }
                                                    if let Some(te) = then_blk.tail.as_deref()
                                                        && let ExprKind::Tuple(es) = &te.kind
                                                        && es.len() == slots.len()
                                                    {
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none()
                                                                && let Some(et) =
                                                                    fill_slot(self, &pts[j], ej)
                                                            {
                                                                slots[j] = Some(et);
                                                            }
                                                        }
                                                    }
                                                    self.hint_env.truncate(mark);
                                                    if let Some(ee) = else_expr.as_deref() {
                                                        let emark = self.hint_env.len();
                                                        let body_e = match &ee.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                for st in &block.stmts {
                                                                    if let StmtKind::Let(__ls) = &st.kind && let LetStmt {
                                                                        pat,
                                                                        ty,
                                                                        init,
                                                                        ..
                                                                    } = __ls.as_ref()
                                                                    {
                                                                        let bty = ty
                                                                            .as_ref()
                                                                            .filter(|te| {
                                                                                !type_expr_has_infer(
                                                                                    te,
                                                                                )
                                                                            })
                                                                            .and_then(|te| {
                                                                                self.sema
                                                                                    .resolve_type(
                                                                                        te,
                                                                                        self.mod_id,
                                                                                        self.self_ty,
                                                                                    )
                                                                                    .ok()
                                                                            })
                                                                            .or_else(|| {
                                                                                init.as_ref()
                                                                                    .and_then(|ie| {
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
                                                                block.tail.as_deref()
                                                            }
                                                            _ => Some(ee),
                                                        };
                                                        if let Some(Expr {
                                                            kind: ExprKind::Tuple(es),
                                                            ..
                                                        }) = body_e
                                                            && es.len() == slots.len()
                                                        {
                                                            for (j, ej) in es.iter().enumerate() {
                                                                if slots[j].is_none()
                                                                    && let Some(et) =
                                                                        fill_slot(self, &pts[j], ej)
                                                                {
                                                                    slots[j] = Some(et);
                                                                }
                                                            }
                                                        }
                                                        self.hint_env.truncate(emark);
                                                    }
                                                }
                                                _ => {}
                                            }
                                            if slots.iter().all(Option::is_some) {
                                                Some(self.sema.types.intern_tuple(
                                                    slots.into_iter().flatten().collect(),
                                                ))
                                            } else {
                                                None
                                            }
                                        })
                                        .or_else(|| {
                                            // Seed `let mut map: Map<_, (Set<_>, ...)> = Default::default();`
                                            // from `let (a, b, ...) = map.entry(k).or_default(); a.insert(v);`
                                            // including inside nested `for` loops.
                                            let PatKind::Ident {
                                                name: map_name,
                                                subpat: None,
                                                ..
                                            } = &pat.kind
                                            else {
                                                return None;
                                            };
                                            let TypeExprKind::Path {
                                                segs: map_segs,
                                                args: map_args,
                                            } = &pt.kind
                                            else {
                                                return None;
                                            };
                                            if map_args.len() != 2 {
                                                return None;
                                            }
                                            let (
                                                GenericArg::Type(k_te),
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Tuple(v_tes),
                                                    ..
                                                }),
                                            ) = (&map_args[0], &map_args[1])
                                            else {
                                                return None;
                                            };
                                            if !matches!(k_te.kind, TypeExprKind::Infer)
                                                || v_tes.is_empty()
                                            {
                                                return None;
                                            }
                                            let map_gid = self
                                                .sema
                                                .resolve_generic_type_path(map_segs, self.mod_id)?;
                                            let rem_stmts = &block.stmts[stmt_idx + 1..];
                                            fn scan_for_entry_tuple(
                                                this: &mut BodyChecker<'_>,
                                                map_name: &str,
                                                v_tes: &[TypeExpr],
                                                stmts: &[Stmt],
                                                tail: Option<&Expr>,
                                            ) -> Option<(TypeId, Vec<TypeId>)> {
                                                for (si, st) in stmts.iter().enumerate() {
                                                    match &st.kind {
                                                        StmtKind::Let(__ls) if let LetStmt {
                                                            pat: lpat,
                                                            init: Some(lie),
                                                            ..
                                                        } = __ls.as_ref() => {
                                                            if let PatKind::Tuple {
                                                                elems: telems,
                                                                ..
                                                            } = &lpat.kind
                                                                && telems.len() == v_tes.len()
                                                                && let ExprKind::MethodCall(__mc) = &lie.kind && let MethodCallExpr {
                                                                    receiver: entry_call,
                                                                    method: m_od,
                                                                    args: od_args,
                                                                    ..
                                                                } = __mc.as_ref()
                                                                && m_od == "or_default"
                                                                && od_args.is_empty()
                                                                && let ExprKind::MethodCall(__mc) = &entry_call.kind && let MethodCallExpr {
                                                                    receiver: map_recv,
                                                                    method: m_en,
                                                                    args: en_args,
                                                                    ..
                                                                } = __mc.as_ref()
                                                                && m_en == "entry"
                                                                && en_args.len() == 1
                                                                && is_var_path(map_recv, map_name)
                                                                && let Some(k_ty) = this
                                                                    .quick_infer_expr_ty(&en_args[0])
                                                            {
                                                                let rest = &stmts[si + 1..];
                                                                let mut v_tys =
                                                                    Vec::with_capacity(v_tes.len());
                                                                let mut all_ok = true;
                                                                for (subp, vte) in
                                                                    telems.iter().zip(v_tes.iter())
                                                                {
                                                                    let vt = if !type_expr_has_infer(
                                                                        vte,
                                                                    ) {
                                                                        this.sema
                                                                            .resolve_type(
                                                                                vte,
                                                                                this.mod_id,
                                                                                this.self_ty,
                                                                            )
                                                                            .ok()
                                                                    } else if let PatKind::Ident {
                                                                        name: sub_n,
                                                                        subpat: None,
                                                                        ..
                                                                    } = &subp.kind
                                                                        && let TypeExprKind::Path {
                                                                            segs: vs,
                                                                            args: va,
                                                                        } = &vte.kind
                                                                        && va.len() == 1
                                                                        && let Some(vgid) = this
                                                                            .sema
                                                                            .resolve_generic_type_path(
                                                                                vs,
                                                                                this.mod_id,
                                                                            )
                                                                    {
                                                                        let prev_tg =
                                                                            this.hint_target_gid;
                                                                        this.hint_target_gid =
                                                                            Some(vgid);
                                                                        let found = this
                                                                            .scan_stmts_for_var_hint(
                                                                                sub_n, rest, tail,
                                                                                None,
                                                                            );
                                                                        this.hint_target_gid =
                                                                            prev_tg;
                                                                        found
                                                                    } else {
                                                                        None
                                                                    };
                                                                    if let Some(vt) = vt {
                                                                        v_tys.push(vt);
                                                                    } else {
                                                                        all_ok = false;
                                                                        break;
                                                                    }
                                                                }
                                                                if all_ok {
                                                                    return Some((k_ty, v_tys));
                                                                }
                                                            }
                                                            if let Some(lt) =
                                                                this.quick_infer_expr_ty(lie)
                                                            {
                                                                this.push_pat_hint_bindings(
                                                                    lpat, lt, map_name,
                                                                );
                                                            }
                                                        }
                                                        StmtKind::Expr { expr: e, .. } => {
                                                            if let Some(r) =
                                                                scan_expr_for_entry_tuple(
                                                                    this, map_name, v_tes, e,
                                                                )
                                                            {
                                                                return Some(r);
                                                            }
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                                tail.and_then(|t| {
                                                    scan_expr_for_entry_tuple(
                                                        this, map_name, v_tes, t,
                                                    )
                                                })
                                            }
                                            fn scan_expr_for_entry_tuple(
                                                this: &mut BodyChecker<'_>,
                                                map_name: &str,
                                                v_tes: &[TypeExpr],
                                                e: &Expr,
                                            ) -> Option<(TypeId, Vec<TypeId>)> {
                                                match &e.kind {
                                                    ExprKind::For(__fe) => { let ForExpr { pat, iter, body, .. } = __fe.as_ref();
                                                        let mark = this.hint_env.len();
                                                        if let Some(et) =
                                                            this.infer_for_iter_elem_ty(iter, true)
                                                        {
                                                            this.push_pat_hint_bindings(
                                                                pat, et, map_name,
                                                            );
                                                        }
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &body.stmts,
                                                            body.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r
                                                    }
                                                    ExprKind::Block { block, .. }
                                                    | ExprKind::Loop { body: block, .. } => {
                                                        let mark = this.hint_env.len();
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &block.stmts,
                                                            block.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r
                                                    }
                                                    ExprKind::While(__wh) => { let WhileExpr { body: block, .. } = __wh.as_ref(); let mark = this.hint_env.len();
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &block.stmts,
                                                            block.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r }
                                                    ExprKind::If { .. } | ExprKind::IfLet(_) => {
                                                        let (then_blk, else_expr) = match &e.kind {
                                                            ExprKind::If {
                                                                then_blk,
                                                                else_expr,
                                                                ..
                                                            } => (then_blk.as_ref(), else_expr),
                                                            ExprKind::IfLet(il) => {
                                                                (&il.then_blk, &il.else_expr)
                                                            }
                                                            _ => unreachable!(),
                                                        };
                                                        let mark = this.hint_env.len();
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &then_blk.stmts,
                                                            then_blk.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r.or_else(|| {
                                                            else_expr.as_deref().and_then(|ee| {
                                                                scan_expr_for_entry_tuple(
                                                                    this, map_name, v_tes, ee,
                                                                )
                                                            })
                                                        })
                                                    }
                                                    _ => None,
                                                }
                                            }
                                            let mark = self.hint_env.len();
                                            let found_kv = scan_for_entry_tuple(
                                                self,
                                                map_name,
                                                v_tes,
                                                rem_stmts,
                                                block.tail.as_deref(),
                                            );
                                            self.hint_env.truncate(mark);
                                            let (k_ty, v_tys) = found_kv?;
                                            let v_tup = self.sema.types.intern_tuple(v_tys);
                                            let tpl_gens =
                                                self.sema.generic_types[map_gid.0 as usize]
                                                    .generics
                                                    .clone();
                                            let tpl_mod =
                                                self.sema.generic_types[map_gid.0 as usize].mod_id;
                                            let mut margs =
                                                vec![MonoArg::Type(k_ty), MonoArg::Type(v_tup)];
                                            for gp in tpl_gens.iter().skip(2) {
                                                if let GenericParam::Type(__tp) = gp && let TypeGenericParam {
                                                    default: Some(d), ..
                                                } = __tp.as_ref()
                                                    && let Ok(dt) =
                                                        self.sema.resolve_type(d, tpl_mod, None)
                                                {
                                                    margs.push(MonoArg::Type(dt));
                                                }
                                            }
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    map_gid, margs, ie.span,
                                                )
                                                .ok()
                                        })
    }
}
