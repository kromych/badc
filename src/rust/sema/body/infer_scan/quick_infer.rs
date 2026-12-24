//! Quick bottom-up expression type inference without emitting HIR or diagnostics.

use super::*;
use crate::rust::sema::infer_cx::solve_expr::expr_key;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn quick_infer_expr_ty_ex(
        &mut self,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        if !default_nums {
            return self.quick_infer_expr_ty(expr);
        }
        if let Some(t) = self.body_type(expr_key(expr)) {
            return Some(t);
        }
        match &expr.kind {
            ExprKind::IntLit { suffix: None, .. } => Some(TY_I32),
            ExprKind::FloatLit(__fl) if let FloatLitExpr { suffix: None, .. } = __fl.as_ref() => {
                Some(TY_F64)
            }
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
                params, ret, body, ..
            } => {
                let mut pnames = Vec::new();
                for p in params {
                    if let PatKind::Ident { name, .. } = &p.pat.kind {
                        pnames.push(name.as_str());
                    }
                }
                let captures_local = self.scopes.iter().any(|sc| {
                    sc.keys()
                        .any(|k| !pnames.contains(&k.as_str()) && expr_mentions_ident(body, k))
                }) || self
                    .hint_env
                    .map
                    .keys()
                    .any(|k| !pnames.contains(&k.as_str()) && expr_mentions_ident(body, k));
                if captures_local {
                    return None;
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
                            ExprKind::Panic(_)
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
                        } else if matches!(
                            &body.kind,
                            ExprKind::Block { block, .. } if block.tail.is_none()
                        ) || matches!(
                            body.kind,
                            ExprKind::Assign { .. } | ExprKind::CompoundAssign { .. }
                        ) {
                            TY_UNIT
                        } else {
                            return None;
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
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && let Some(et) =
                        self.quick_infer_generic_enum_ctor(segs, args, true, expr.span)
                {
                    return Some(et);
                }
                self.quick_infer_expr_ty(expr)
            }
            ExprKind::Block { block, .. } => self.quick_infer_expr_ty(expr).or_else(|| {
                let tail = block.tail.as_deref()?;
                let ExprKind::Path { segs, args: __pa } = &tail.kind else {
                    return None;
                };
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if segs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
                    return None;
                }
                let vname = &segs[0];
                let vgid = self.sema.core_vec_gid()?;
                let has_vec_init = block.stmts.iter().any(|st| {
                    matches!(
                        &st.kind,
                        StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                            pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                            init: Some(ie),
                            ..
                        } if name == vname && self.extract_unannotated_ctor_gid(ie) == Some(vgid)))
                });
                if !has_vec_init {
                    return None;
                }
                for st in &block.stmts {
                    if let StmtKind::Expr { expr: se, .. } = &st.kind
                        && let ExprKind::MethodCall(__mc) = &se.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args: margs,
                            ..
                        } = __mc.as_ref()
                        && method == "push"
                        && margs.len() == 1
                        && is_var_path(receiver, vname)
                        && let Some(et) = self.quick_infer_expr_ty_ex(&margs[0], true)
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(et)], expr.span)
                            .ok();
                    }
                }
                None
            }),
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

    pub(super) fn quick_infer_generic_enum_ctor(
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
        let all_bound = tpl.generics.iter().all(|gp| match gp {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, .. } = __tp.as_ref();
                inf_types.contains_key(name)
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, .. } = __cp.as_ref();
                inf_consts.contains_key(name)
            }
        });
        if !all_bound {
            return None;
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
        if let Some(t) = self.body_type(expr_key(expr)) {
            return Some(t);
        }
        match &expr.kind {
            ExprKind::IntLit {
                suffix: Some(s), ..
            } => Some(self.sema.int_suffix_to_type(*s)),
            ExprKind::FloatLit(__fl)
                if let FloatLitExpr {
                    suffix: Some(FloatSuffix::F32),
                    ..
                } = __fl.as_ref() =>
            {
                Some(TY_F32)
            }
            ExprKind::FloatLit(__fl)
                if let FloatLitExpr {
                    suffix: Some(FloatSuffix::F64),
                    ..
                } = __fl.as_ref() =>
            {
                Some(TY_F64)
            }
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
                    TypeExprKind::Infer => None,
                    TypeExprKind::Ptr { mutable, inner: pi }
                        if matches!(pi.kind, TypeExprKind::Infer) =>
                    {
                        if matches!(self.sema.types.get(src), TypeKind::Ptr { .. }) {
                            return None;
                        }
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
            ExprKind::QualifiedPath(__qe) => {
                let QualifiedPathExpr {
                    self_ty: qself,
                    trait_path,
                    item,
                    ..
                } = __qe.as_ref();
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
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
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
                    .or_else(|| match self.sema.types.get(it) {
                        TypeKind::Ptr { inner: p, .. } => Some(*p),
                        _ => None,
                    })
                    .or_else(|| self.sema.box_inner_ty(it))
                    .or_else(|| {
                        self.sema
                            .core_trait_id("ops", "Deref")
                            .and_then(|dtid| self.sema.resolve_assoc_type(it, Some(dtid), "Target"))
                    })
            }
            ExprKind::Closure {
                params, ret, body, ..
            } => {
                let mut pnames = Vec::new();
                for p in params {
                    if let PatKind::Ident { name, .. } = &p.pat.kind {
                        pnames.push(name.as_str());
                    }
                }
                let captures_local = self.scopes.iter().any(|sc| {
                    sc.keys()
                        .any(|k| !pnames.contains(&k.as_str()) && expr_mentions_ident(body, k))
                }) || self
                    .hint_env
                    .map
                    .keys()
                    .any(|k| !pnames.contains(&k.as_str()) && expr_mentions_ident(body, k));
                if captures_local {
                    return None;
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
                            ExprKind::Panic(_)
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
                        } else if matches!(
                            &body.kind,
                            ExprKind::Block { block, .. } if block.tail.is_none()
                        ) || matches!(
                            body.kind,
                            ExprKind::Assign { .. } | ExprKind::CompoundAssign { .. }
                        ) {
                            TY_UNIT
                        } else {
                            return None;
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
                let idx_is_range = matches!(index.kind, ExprKind::Range { .. })
                    || self.quick_infer_expr_ty(index).is_some_and(|it| {
                        self.sema.mono_type_origin.get(&it).is_some_and(|(gid, _)| {
                            matches!(
                                self.sema.generic_types[gid.0 as usize].name.as_str(),
                                "Range"
                                    | "RangeFrom"
                                    | "RangeTo"
                                    | "RangeInclusive"
                                    | "RangeToInclusive"
                            )
                        }) || matches!(
                            self.sema.types.get(it),
                            TypeKind::Struct(st) if st.name == "RangeFull"
                        )
                    });
                let idx_ty_opt = if idx_is_range {
                    None
                } else {
                    self.quick_infer_expr_ty(index)
                        .or_else(|| is_untyped_int_expr(index).then_some(TY_USIZE))
                };
                let idx_is_non_int =
                    !idx_is_range && idx_ty_opt.is_some_and(|it| !self.sema.types.is_int(it));
                let mut elem = None;
                for _ in 0..4 {
                    if !idx_is_non_int {
                        if let Some(vt) = self.sema.vec_elem_ty(bt) {
                            elem = Some(vt);
                            break;
                        }
                        match self.sema.types.get(bt) {
                            TypeKind::Array { elem: e, .. } | TypeKind::Slice(e) => {
                                elem = Some(*e);
                                break;
                            }
                            _ => {}
                        }
                    }
                    if !idx_is_range
                        && let Some(out_ty) =
                            crate::rust::sema::infer_cx::queries::solve_index_output_ty(
                                self, bt, idx_ty_opt, expr.span,
                            )
                    {
                        elem = Some(out_ty);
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
                    if idx_is_range
                        && (matches!(self.sema.types.get(bt), TypeKind::Str)
                            || self.sema.is_string_ty(bt))
                    {
                        return Some(TY_STR);
                    }
                    if idx_is_range
                        && matches!(self.sema.types.get(bt), TypeKind::Struct(_))
                        && let Some(idx_tid) = self.sema.core_trait_id("ops", "Index")
                        && let Some(idx_ty) = self.quick_infer_expr_ty(index)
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
                    if !idx_is_range && let Some(idx_tid) = self.sema.core_trait_id("ops", "Index")
                    {
                        if let Some(idx_ty) = idx_ty_opt {
                            if let Some(out_ty) = self.sema.resolve_assoc_type_with_args(
                                bt,
                                Some(idx_tid),
                                &[idx_ty],
                                "Output",
                                &[],
                                self.mod_id,
                                self.self_ty,
                                expr.span,
                            ) {
                                return Some(out_ty);
                            }
                        } else if let Some(out_ty) =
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
                if idx_is_range {
                    Some(self.sema.types.intern_slice(elem))
                } else {
                    Some(elem)
                }
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path,
                    ty_args,
                    fields,
                    ..
                } = __sl.as_ref();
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
                while let ExprKind::MethodCall(__mc) = &base.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                    && matches!(method.as_str(), "map_err" | "ok_or" | "ok_or_else")
                    && args.len() == 1
                {
                    base = receiver;
                }
                if let ExprKind::MethodCall(__mc) = &base.kind
                    && let MethodCallExpr { method, args, .. } = __mc.as_ref()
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
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { path, elems, .. } = __ts.as_ref();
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
                                PatKind::Struct(__sp) => {
                                    let StructPat { path, fields, .. } = __sp.as_ref();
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
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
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
                        lt.or_else(|| {
                            rt.filter(|&r| {
                                self.sema.types.is_numeric(r)
                                    || r == TY_BOOL
                                    || self.sema.types.deref_inner(r).is_some_and(|i| {
                                        self.sema.types.is_numeric(i) || i == TY_BOOL
                                    })
                            })
                        })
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
            ExprKind::Call { callee, args } => self.quick_infer_call_expr_ty(expr, callee, args),
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref();
                self.quick_infer_method_call_expr_ty(expr, receiver, method, ty_args, args)
            }
            ExprKind::Field { base, field } => {
                if let FieldName::Named(fname) = field
                    && fname != "await"
                    && let ExprKind::Path { segs, args: __pa } = &base.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && self.lookup_local(&segs[0]).is_none()
                    && let Some(fty) = self.capturable_field_ty(&segs[0], fname)
                {
                    return Some(fty);
                }
                if matches!(field, FieldName::Named(n) if n == "await")
                    && let ExprKind::Call { callee, args } = &base.kind
                    && let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let ty_args = __pa.ty_args();
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    if let Some(TypeExpr {
                        kind: TypeExprKind::ImplTrait(__it),
                        ..
                    }) = &tpl.decl.ret
                        && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                        && let Some((_, _, out_te)) =
                            assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
                    {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        for (gp, ga) in tpl.decl.generics.iter().zip(ty_args.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(te)) = (gp, ga)
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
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
                    && let ExprKind::MethodCall(__mc) = &base.kind
                    && let MethodCallExpr {
                        receiver: mrecv,
                        method: mm,
                        ty_args: mta,
                        args: margs,
                    } = __mc.as_ref()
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
                            kind: TypeExprKind::ImplTrait(__it),
                            ..
                        }) = &fdecl.ret
                        && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
                        && let Some((_, _, out_te)) =
                            assoc_bounds.iter().find(|(_, aname, _)| aname == "Output")
                    {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        for (gp, ga) in fdecl.generics.iter().zip(mta.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(te)) = (gp, ga)
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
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
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam { name, .. } = __tp.as_ref()
                                        && !inf_types.contains_key(name) =>
                                {
                                    Some(name.as_str())
                                }
                                _ => None,
                            })
                            .collect();
                        if !unbound_names.is_empty() {
                            self.sema.sync_trait_impl_index();
                            for gp in &fdecl.generics {
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam {
                                        name,
                                        trait_bound_args,
                                        ..
                                    } = __tp.as_ref()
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
                if matches!(field, FieldName::Named(n) if n == "await")
                    && let ExprKind::MethodCall(__mc) = &base.kind
                    && let MethodCallExpr {
                        receiver: st_recv,
                        method: st_m,
                        ty_args: st_ta,
                        args: st_args,
                    } = __mc.as_ref()
                    && st_m == "next"
                    && st_ta.is_empty()
                    && st_args.is_empty()
                    && let Some(st_ty) = self.quick_infer_expr_ty(st_recv)
                    && let st_inner = self.sema.types.deref_inner(st_ty).unwrap_or(st_ty)
                    && let Some(item_ty) = self.sema.resolve_assoc_type(st_inner, None, "Item")
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(item_ty)],
                        expr.span,
                    )
                {
                    return Some(ot);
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
                        StmtKind::Let(__ls)
                            if let LetStmt {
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
                            } = __ls.as_ref()
                                && name == "__select_result" =>
                        {
                            Some(sb)
                        }
                        _ => None,
                    })
                    && let Some(fut_tid) = self.sema.core_future_trait_id()
                {
                    let mut fut_outs: BTreeMap<String, TypeId> = BTreeMap::new();
                    for sst in &sel_blk.stmts {
                        if let StmtKind::Let(__ls) = &sst.kind
                            && let LetStmt {
                                pat:
                                    Pat {
                                        kind: PatKind::Ident { name, .. },
                                        ..
                                    },
                                init: Some(fie),
                                ..
                            } = __ls.as_ref()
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
                        if let StmtKind::Let(__ls) = &sst.kind
                            && let LetStmt {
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
                            } = __ls.as_ref()
                            && pfn == "__poll_fn"
                            && let ExprKind::Block { block: pfb, .. } = &pf_body.kind
                        {
                            for pst in &pfb.stmts {
                                if let StmtKind::Let(__ls) = &pst.kind
                                    && let LetStmt {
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
                                    } = __ls.as_ref()
                                    && vn.starts_with('_')
                                    && !vn.starts_with("__")
                                    && !fut_outs.contains_key(vn)
                                    && let ExprKind::Block { block: vblk, .. } = &vb.kind
                                    && let Some(StmtKind::Let(__ls)) =
                                        vblk.stmts.first().map(|s| &s.kind)
                                    && let LetStmt {
                                        pat:
                                            Pat {
                                                kind: PatKind::Ident { name: bvar, .. },
                                                ..
                                            },
                                        ..
                                    } = __ls.as_ref()
                                {
                                    let var_expr = Expr {
                                        kind: ExprKind::Path {
                                            segs: vec![bvar.clone()],
                                            args: PathArgs::EMPTY,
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
                        if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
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
                            StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                init: Some(Expr { kind: ExprKind::Call { callee, .. }, .. }),
                                ..
                            } if name == vname && matches!(
                                &callee.kind,
                                ExprKind::Path { segs: csegs, .. }
                                if csegs.len() >= 2
                                    && csegs[csegs.len() - 2] == "Vec"
                                    && matches!(csegs.last().map(String::as_str), Some("new" | "with_capacity"))
                            )))
                    });
                    if is_vec_init {
                        let env_mark = self.hint_env.len();
                        for st in &block.stmts {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat:
                                        Pat {
                                            kind: PatKind::Ident { name, .. },
                                            ..
                                        },
                                    init: Some(ie),
                                    ..
                                } = __ls.as_ref()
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
                                    ExprKind::MethodCall(__mc)
                                        if let MethodCallExpr {
                                            receiver,
                                            method,
                                            args: margs,
                                            ..
                                        } = __mc.as_ref()
                                            && method == "push"
                                            && margs.len() == 1
                                            && is_var_path(receiver, vname) =>
                                    {
                                        Some(&margs[0])
                                    }
                                    ExprKind::If { then_blk, .. } => {
                                        then_blk.stmts.iter().find_map(|ist| match &ist.kind {
                                            StmtKind::Let(__ls)
                                                if let LetStmt {
                                                    pat:
                                                        Pat {
                                                            kind: PatKind::Ident { name, .. },
                                                            ..
                                                        },
                                                    init: Some(ie),
                                                    ..
                                                } = __ls.as_ref()
                                                    && name == "__vec_val" =>
                                            {
                                                Some(ie)
                                            }
                                            _ => None,
                                        })
                                    }
                                    ExprKind::While(__wh) => {
                                        let WhileExpr { body, .. } = __wh.as_ref();
                                        body.stmts.iter().find_map(|wst| match &wst.kind {
                                            StmtKind::Expr { expr: wse, .. } => match &wse.kind {
                                                ExprKind::MethodCall(__mc)
                                                    if let MethodCallExpr {
                                                        receiver,
                                                        method,
                                                        args: margs,
                                                        ..
                                                    } = __mc.as_ref()
                                                        && method == "push"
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
                                && let Some(et) = self.quick_infer_expr_ty(arg)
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
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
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
                                } = __ls.as_ref()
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
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                    {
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
                            args: __pa,
                        } = &base.kind
                        else {
                            return None;
                        };
                        let bpta = __pa.parent_ty_args();
                        let bta = __pa.ty_args();
                        if bsegs.len() != 1 || !bpta.is_empty() || !bta.is_empty() {
                            return None;
                        }
                        let vname = &bsegs[0];
                        let sname = block.stmts.iter().rev().find_map(|st| {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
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
                                            kind: ExprKind::StructLit(__sl),
                                            ..
                                        }),
                                    ..
                                } = __ls.as_ref()
                                && let StructLitExpr { path, .. } = __sl.as_ref()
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
                                    | ExprKind::Panic(_)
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
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee: scrut,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                let env_mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrut) {
                    self.push_pat_hint_bindings(pat, sty, "");
                } else {
                    self.push_pat_shadow_none(pat, "");
                }
                for st in &then_blk.stmts {
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                    {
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
                t_res
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| self.quick_infer_expr_ty(e))
                    })
                    .or_else(|| {
                        let t_tail = then_blk.tail.as_deref()?;
                        let e_tail = match &else_expr.as_deref()?.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref()?,
                            _ => else_expr.as_deref()?,
                        };
                        fn extract_res_ctor(e: &Expr) -> Option<(bool, &Expr)> {
                            let ExprKind::Call { callee, args } = &e.kind else {
                                return None;
                            };
                            if args.len() != 1 {
                                return None;
                            }
                            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                                return None;
                            };
                            let parent_ty_args = __pa.parent_ty_args();
                            let ty_args = __pa.ty_args();
                            if !parent_ty_args.is_empty() || !ty_args.is_empty() {
                                return None;
                            }
                            match segs.last().map(String::as_str)? {
                                "Ok" => Some((true, &args[0])),
                                "Err" => Some((false, &args[0])),
                                _ => None,
                            }
                        }
                        let (k1, a1) = extract_res_ctor(t_tail)?;
                        let (k2, a2) = extract_res_ctor(e_tail)?;
                        if k1 == k2 {
                            return None;
                        }
                        let (ok_e, err_e) = if k1 { (a1, a2) } else { (a2, a1) };
                        let ok_t = self.quick_infer_expr_ty(ok_e)?;
                        let err_t = self.quick_infer_expr_ty(err_e)?;
                        let rgid = self.sema.core_result_gid()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(ok_t), MonoArg::Type(err_t)],
                                expr.span,
                            )
                            .ok()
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
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt { pat, ty, init, .. } = __ls.as_ref()
                    {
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
                t_res
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| self.quick_infer_expr_ty(e))
                    })
                    .or_else(|| {
                        let t_tail = then_blk.tail.as_deref()?;
                        let e_tail = match &else_expr.as_deref()?.kind {
                            ExprKind::Block { block, .. } => block.tail.as_deref()?,
                            _ => else_expr.as_deref()?,
                        };
                        fn extract_res_ctor(e: &Expr) -> Option<(bool, &Expr)> {
                            let ExprKind::Call { callee, args } = &e.kind else {
                                return None;
                            };
                            if args.len() != 1 {
                                return None;
                            }
                            let ExprKind::Path { segs, args: __pa } = &callee.kind else {
                                return None;
                            };
                            let parent_ty_args = __pa.parent_ty_args();
                            let ty_args = __pa.ty_args();
                            if !parent_ty_args.is_empty() || !ty_args.is_empty() {
                                return None;
                            }
                            match segs.last().map(String::as_str)? {
                                "Ok" => Some((true, &args[0])),
                                "Err" => Some((false, &args[0])),
                                _ => None,
                            }
                        }
                        let (k1, a1) = extract_res_ctor(t_tail)?;
                        let (k2, a2) = extract_res_ctor(e_tail)?;
                        if k1 == k2 {
                            return None;
                        }
                        let (ok_e, err_e) = if k1 { (a1, a2) } else { (a2, a1) };
                        let ok_t = self.quick_infer_expr_ty(ok_e)?;
                        let err_t = self.quick_infer_expr_ty(err_e)?;
                        let rgid = self.sema.core_result_gid()?;
                        self.sema
                            .instantiate_generic_type_mono(
                                rgid,
                                vec![MonoArg::Type(ok_t), MonoArg::Type(err_t)],
                                expr.span,
                            )
                            .ok()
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
                            ExprKind::IfLet(__il) => {
                                let IfLetExpr {
                                    pat,
                                    scrutinee,
                                    then_blk,
                                    else_expr,
                                } = __il.as_ref();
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
                            StmtKind::Let(__ls) => {
                                let LetStmt {
                                    pat,
                                    ty,
                                    init,
                                    else_blk,
                                    ..
                                } = __ls.as_ref();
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
}
