//! Iterator item and `collect` use inference, plus index and byte-buffer statement scanning.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn infer_iter_next_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let ExprKind::MethodCall(__mc) = &init.kind else {
            return None;
        };
        let MethodCallExpr {
            receiver,
            method,
            ty_args,
            args,
        } = __mc.as_ref();
        if !ty_args.is_empty() || !args.is_empty() {
            return None;
        }
        let rty = self.quick_infer_expr_ty_ex(receiver, true)?;
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema
                .find_trait_impl_method_ex(rty, method, None, &[], true)?;
        if fdecl.generics.len() != 1 {
            return None;
        }
        let GenericParam::Type(__tp) = &fdecl.generics[0] else {
            return None;
        };
        let TypeGenericParam { name: gname, .. } = __tp.as_ref();
        let ret_te = fdecl.ret.as_ref()?;
        let is_next_call = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { receiver: mr, method: mm, args: ma, .. } = __mc.as_ref(); mm == "next" && ma.is_empty() && is_var_path(mr, name) })
        };
        let mut next_opt_ty: Option<TypeId> = None;
        let scan_expr_next = |this: &mut Self, e: &Expr| -> Option<TypeId> {
            match &e.kind {
                ExprKind::Binary {
                    op: BinOpKind::Eq | BinOpKind::Ne,
                    lhs,
                    rhs,
                } => {
                    if is_next_call(lhs) {
                        this.quick_infer_expr_ty_ex(rhs, true)
                    } else if is_next_call(rhs) {
                        this.quick_infer_expr_ty_ex(lhs, true)
                    } else {
                        None
                    }
                }
                ExprKind::AssertEq(__aq) => {
                    let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                    if is_next_call(lhs) {
                        this.quick_infer_expr_ty_ex(rhs, true)
                    } else if is_next_call(rhs) {
                        this.quick_infer_expr_ty_ex(lhs, true)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };
        for st in rem_stmts {
            if let StmtKind::Expr { expr: se, .. } = &st.kind
                && let Some(t) = scan_expr_next(self, se)
            {
                next_opt_ty = Some(t);
                break;
            }
        }
        if next_opt_ty.is_none()
            && let Some(te) = tail
        {
            next_opt_ty = scan_expr_next(self, te);
        }
        let opt_ty = next_opt_ty?;
        let item_ty = match self.sema.types.get(opt_ty) {
            TypeKind::Enum(et) => et
                .variants
                .iter()
                .find(|v| v.name == "Some" && v.fields.len() == 1)
                .map(|v| v.fields[0].ty),
            _ => None,
        }?;
        let mut inf_types = BTreeMap::new();
        inf_types.insert(gname.clone(), item_ty);
        self.try_resolve_under(
            ret_te,
            fn_mod,
            Some(rty),
            Some(&imp_subst),
            &inf_types,
            &BTreeMap::new(),
        )
    }

    pub(in super::super) fn extract_collect_item_ty(
        &mut self,
        expected: TypeId,
        span: Span,
    ) -> Option<TypeId> {
        if let Some(et) = self.sema.vec_elem_ty(expected) {
            return Some(et);
        }
        if let Some((gid, margs)) = self.sema.mono_type_origin.get(&expected).cloned() {
            let eff = self.unwrap_generic_type_alias(gid);
            if Some(eff) == self.sema.core_result_gid()
                && let (Some(MonoArg::Type(ok_ty)), Some(MonoArg::Type(err_ty))) =
                    (margs.first(), margs.get(1))
                && let Some(inner_item) = self.extract_collect_item_ty(*ok_ty, span)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(
                        eff,
                        vec![MonoArg::Type(inner_item), MonoArg::Type(*err_ty)],
                        span,
                    )
                    .ok();
            }
            if Some(eff) == self.sema.core_option_gid()
                && let Some(MonoArg::Type(some_ty)) = margs.first()
                && let Some(inner_item) = self.extract_collect_item_ty(*some_ty, span)
            {
                return self
                    .sema
                    .instantiate_generic_type_mono(eff, vec![MonoArg::Type(inner_item)], span)
                    .ok();
            }
            match self.sema.generic_types[eff.0 as usize].name.as_str() {
                "HashMap" | "BTreeMap" | "IndexMap" => {
                    if let (Some(MonoArg::Type(k)), Some(MonoArg::Type(v))) =
                        (margs.first(), margs.get(1))
                    {
                        return Some(self.sema.types.intern_tuple(vec![*k, *v]));
                    }
                }
                "HashSet" | "BTreeSet" | "VecDeque" | "BinaryHeap" | "IndexSet" | "UnordSet" => {
                    if let Some(MonoArg::Type(e)) = margs.first() {
                        return Some(*e);
                    }
                }
                _ => {}
            }
        }
        let inner = self
            .sema
            .box_inner_ty(expected)
            .or_else(|| self.sema.types.deref_inner(expected))
            .unwrap_or(expected);
        if let TypeKind::Slice(e) = *self.sema.types.get(inner) {
            return Some(e);
        }
        None
    }

    fn unwrap_iter_collect_item_use(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        if !expr_mentions_ident(expr, name) {
            return None;
        }
        fn is_iter_chain_containing(e: &Expr, name: &str) -> bool {
            if is_var_path(e, name) {
                return true;
            }
            match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                    expr,
                } => is_iter_chain_containing(expr, name),
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref()
                        && method == "chain"
                        && args.len() == 1 =>
                {
                    is_iter_chain_containing(receiver, name)
                        || is_iter_chain_containing(&args[0], name)
                }
                ExprKind::MethodCall(__mc2)
                    if let MethodCallExpr {
                        receiver, method, ..
                    } = __mc2.as_ref()
                        && matches!(
                            method.as_str(),
                            "clone"
                                | "into_iter"
                                | "iter"
                                | "rev"
                                | "filter"
                                | "take"
                                | "skip"
                                | "inspect"
                                | "peekable"
                                | "fuse"
                                | "cycle"
                                | "step_by"
                                | "collect"
                        ) =>
                {
                    is_iter_chain_containing(receiver, name)
                }
                _ => false,
            }
        }
        match &expr.kind {
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "collect"
                    && args.is_empty()
                    && is_iter_chain_containing(receiver, name) =>
            {
                self.extract_collect_item_ty(expected, expr.span)
            }
            ExprKind::Try(inner) => {
                let mut wrapped = None;
                if let Some((rgid, rmargs)) = self.sema.mono_type_origin.get(&self.ret_ty).cloned()
                {
                    let eff = self.unwrap_generic_type_alias(rgid);
                    if Some(eff) == self.sema.core_result_gid()
                        && let Some(MonoArg::Type(err_ty)) = rmargs.get(1)
                    {
                        wrapped = self
                            .sema
                            .instantiate_generic_type_mono(
                                eff,
                                vec![MonoArg::Type(expected), MonoArg::Type(*err_ty)],
                                expr.span,
                            )
                            .ok();
                    } else if Some(eff) == self.sema.core_option_gid() {
                        wrapped = self
                            .sema
                            .instantiate_generic_type_mono(
                                eff,
                                vec![MonoArg::Type(expected)],
                                expr.span,
                            )
                            .ok();
                    }
                }
                wrapped.and_then(|w| self.unwrap_iter_collect_item_use(inner, name, w))
            }
            ExprKind::Call { callee, args } if args.len() == 1 => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    let last = segs.last().map(String::as_str);
                    if let TypeKind::Enum(et) = self.sema.types.get(expected).clone()
                        && let Some(v) = et
                            .variants
                            .iter()
                            .find(|v| Some(v.name.as_str()) == last && v.fields.len() == 1)
                    {
                        return self.unwrap_iter_collect_item_use(&args[0], name, v.fields[0].ty);
                    }
                    if last == Some("new")
                        && let Some(inner_t) = self
                            .sema
                            .box_inner_ty(expected)
                            .or_else(|| self.sema.rc_inner_ty(expected))
                            .or_else(|| {
                                let (gid, margs) = self.sema.mono_type_origin.get(&expected)?;
                                if self.sema.generic_types[gid.0 as usize].name == "Arc"
                                    && let Some(MonoArg::Type(t)) = margs.first()
                                {
                                    Some(*t)
                                } else {
                                    None
                                }
                            })
                    {
                        return self.unwrap_iter_collect_item_use(&args[0], name, inner_t);
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        let (gmod, ggens, gp0, gret) = {
                            let tpl = &self.sema.generic_fns[gfid.0 as usize];
                            let p0 = match tpl.decl.params.first() {
                                Some(FnParam::Typed { ty, .. }) if tpl.decl.params.len() == 1 => {
                                    Some(ty.clone())
                                }
                                _ => None,
                            };
                            (
                                tpl.mod_id,
                                tpl.decl.generics.clone(),
                                p0,
                                tpl.decl.ret.clone(),
                            )
                        };
                        if let (Some(p0_te), Some(ret_te)) = (gp0, gret) {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &ret_te, expected, &ggens, &mut inf_t, &mut inf_c, gmod, None,
                            );
                            if let Some(p0_ty) =
                                self.try_resolve_under(&p0_te, gmod, None, None, &inf_t, &inf_c)
                            {
                                return self.unwrap_iter_collect_item_use(&args[0], name, p0_ty);
                            }
                        }
                    }
                    if let TypeKind::Struct(st) = self.sema.types.get(expected).clone()
                        && st.fields.len() == 1
                    {
                        return self.unwrap_iter_collect_item_use(&args[0], name, st.fields[0].ty);
                    }
                }
                None
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { fields, .. } = __sl.as_ref();
                if let TypeKind::Struct(st) = self.sema.types.get(expected).clone() {
                    for (fname, fval) in fields {
                        if expr_mentions_ident(fval, name)
                            && let Some(sf) = st.fields.iter().find(|f| f.name == *fname)
                            && let Some(t) = self.unwrap_iter_collect_item_use(fval, name, sf.ty)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Tuple(es) => {
                if let TypeKind::Tuple(tt) = self.sema.types.get(expected).clone()
                    && tt.elems.len() == es.len()
                {
                    for (e, &ty) in es.iter().zip(tt.elems.iter()) {
                        if let Some(t) = self.unwrap_iter_collect_item_use(e, name, ty) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Block { block, .. } => block
                .tail
                .as_deref()
                .and_then(|te| self.unwrap_iter_collect_item_use(te, name, expected)),
            _ => None,
        }
    }

    pub(in super::super) fn infer_iter_item_hint_from_uses(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for (st_idx, st) in rem_stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_iter_item_use(name, expr) {
                        found = Some(t);
                        break;
                    }
                }
                StmtKind::Let(__ls)
                    if let LetStmt {
                        pat,
                        ty,
                        init: Some(ie),
                        ..
                    } = __ls.as_ref() =>
                {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| {
                            if expr_mentions_ident(ie, name)
                                && let PatKind::Ident {
                                    name: vname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && vname != name
                            {
                                let prev_tgid = self.hint_target_gid;
                                if let Some(TypeExpr {
                                    kind: TypeExprKind::Path { segs, .. },
                                    ..
                                }) = ty
                                    && let Some(raw_g) =
                                        self.sema.resolve_generic_type_path(segs, self.mod_id)
                                {
                                    self.hint_target_gid =
                                        Some(self.unwrap_generic_type_alias(raw_g));
                                }
                                let r = self.infer_local_hint(
                                    vname,
                                    &rem_stmts[st_idx + 1..],
                                    tail,
                                    block_expected,
                                );
                                self.hint_target_gid = prev_tgid;
                                r
                            } else {
                                None
                            }
                        });
                    if let Some(at) = ann
                        && let Some(t) = self.unwrap_iter_collect_item_use(ie, name, at)
                    {
                        found = Some(t);
                        break;
                    }
                    if let Some(t) = self.scan_expr_for_iter_item_use(name, ie) {
                        found = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, name) {
                        break;
                    }
                    let bty = ann.or_else(|| self.quick_infer_expr_ty(ie)).or_else(|| {
                        if let PatKind::Ident {
                            name: vname,
                            subpat: None,
                            ..
                        } = &pat.kind
                        {
                            self.infer_local_hint(
                                vname,
                                &rem_stmts[st_idx + 1..],
                                tail,
                                block_expected,
                            )
                        } else {
                            None
                        }
                    });
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, name);
                    }
                }
                StmtKind::Let(__ls) => {
                    let LetStmt { pat, .. } = __ls.as_ref();
                    if pat_binds_name(pat, name) {
                        break;
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if found.is_none()
            && let (Some(te), Some(exp)) = (tail, block_expected)
        {
            found = self.unwrap_iter_collect_item_use(te, name, exp);
        }
        if found.is_none() {
            found = tail.and_then(|te| self.scan_expr_for_iter_item_use(name, te));
        }
        self.hint_env.truncate(env_mark);
        found
    }

    fn is_iter_chain_of(e: &Expr, name: &str) -> bool {
        if is_var_path(e, name) {
            return true;
        }
        match &e.kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } => Self::is_iter_chain_of(expr, name),
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref()
                    && method == "chain"
                    && args.len() == 1 =>
            {
                Self::is_iter_chain_of(receiver, name) || Self::is_iter_chain_of(&args[0], name)
            }
            ExprKind::MethodCall(__mc)
                if let MethodCallExpr {
                    receiver, method, ..
                } = __mc.as_ref()
                    && matches!(
                        method.as_str(),
                        "clone"
                            | "into_iter"
                            | "iter"
                            | "rev"
                            | "filter"
                            | "take"
                            | "skip"
                            | "inspect"
                            | "peekable"
                            | "fuse"
                            | "cycle"
                            | "step_by"
                    ) =>
            {
                Self::is_iter_chain_of(receiver, name)
            }
            _ => false,
        }
    }

    fn scan_expr_for_iter_item_use(&mut self, name: &str, expr: &Expr) -> Option<TypeId> {
        let is_next_call = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { receiver, method, args, .. } = __mc.as_ref(); method == "next" && args.is_empty() && is_var_path(receiver, name) })
        };
        let is_next_unwrap = |e: &Expr| -> bool {
            matches!(
                &e.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { receiver, method, .. } = __mc.as_ref(); matches!(method.as_str(), "unwrap" | "expect") && is_next_call(receiver) })
        };
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                let mut cur = rhs.as_ref();
                let mut unwraps = 0usize;
                let mut saw_res = false;
                loop {
                    match &cur.kind {
                        ExprKind::Try(inner) => {
                            unwraps += 1;
                            cur = inner;
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver, method, ..
                            } = __mc.as_ref()
                                && matches!(
                                    method.as_str(),
                                    "ok_or" | "ok_or_else" | "map_err" | "context" | "with_context"
                                ) =>
                        {
                            if method == "map_err" {
                                saw_res = true;
                            }
                            cur = receiver;
                        }
                        ExprKind::MethodCall(__mc)
                            if let MethodCallExpr {
                                receiver, method, ..
                            } = __mc.as_ref()
                                && matches!(method.as_str(), "unwrap" | "expect") =>
                        {
                            unwraps += 1;
                            cur = receiver;
                        }
                        _ => break,
                    }
                }
                if is_next_call(cur)
                    && unwraps >= 1
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                {
                    if (unwraps >= 2 || saw_res)
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(lt), MonoArg::Type(TY_UNIT)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                    return Some(lt);
                }
                self.scan_expr_for_iter_item_use(name, lhs)
                    .or_else(|| self.scan_expr_for_iter_item_use(name, rhs))
            }
            ExprKind::AssertEq(_)
            | ExprKind::Binary {
                op: BinOpKind::Eq | BinOpKind::Ne,
                ..
            } => {
                let (lhs, rhs) = match &expr.kind {
                    ExprKind::AssertEq(ae) => (&ae.lhs, &ae.rhs),
                    ExprKind::Binary { lhs, rhs, .. } => (lhs, rhs),
                    _ => unreachable!(),
                };
                if is_next_unwrap(lhs)
                    && let Some(t) = self.quick_infer_expr_ty_ex(rhs, true)
                {
                    return Some(t);
                }
                if is_next_unwrap(rhs)
                    && let Some(t) = self.quick_infer_expr_ty_ex(lhs, true)
                {
                    return Some(t);
                }
                if is_next_call(lhs)
                    && let Some(ot) = self.quick_infer_expr_ty_ex(rhs, true)
                    && let TypeKind::Enum(et) = self.sema.types.get(ot)
                    && let Some(sv) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                {
                    return Some(sv.fields[0].ty);
                }
                if is_next_call(rhs)
                    && let Some(ot) = self.quick_infer_expr_ty_ex(lhs, true)
                    && let TypeKind::Enum(et) = self.sema.types.get(ot)
                    && let Some(sv) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                {
                    return Some(sv.fields[0].ty);
                }
                self.scan_expr_for_iter_item_use(name, lhs)
                    .or_else(|| self.scan_expr_for_iter_item_use(name, rhs))
            }
            ExprKind::Return { value: Some(inner) } => self
                .unwrap_iter_collect_item_use(inner, name, self.ret_ty)
                .or_else(|| self.scan_expr_for_iter_item_use(name, inner)),
            ExprKind::Try(inner) | ExprKind::Unary { expr: inner, .. } => {
                self.scan_expr_for_iter_item_use(name, inner)
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.infer_iter_item_hint_from_uses(name, &block.stmts, block.tail.as_deref(), None)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_iter_item_use(name, cond)
                .or_else(|| {
                    self.infer_iter_item_hint_from_uses(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    )
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_iter_item_use(name, e))
                }),
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                self.scan_expr_for_iter_item_use(name, cond).or_else(|| {
                    self.infer_iter_item_hint_from_uses(
                        name,
                        &body.stmts,
                        body.tail.as_deref(),
                        None,
                    )
                })
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body,
                    ..
                } = __wl.as_ref();
                if is_next_call(scrutinee)
                    && let PatKind::TupleStruct(__ts) = &pat.kind
                    && let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some")
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &elems[0].kind
                    && bname != name
                    && let Some(item_ty) =
                        self.scan_stmts_for_var_hint(bname, &body.stmts, body.tail.as_deref(), None)
                {
                    return Some(item_ty);
                }
                self.scan_expr_for_iter_item_use(name, scrutinee)
                    .or_else(|| {
                        if pat_binds_name(pat, name) {
                            return None;
                        }
                        self.infer_iter_item_hint_from_uses(
                            name,
                            &body.stmts,
                            body.tail.as_deref(),
                            None,
                        )
                    })
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                if is_var_path(iter, name)
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                    && bname != name
                    && let Some(item_ty) =
                        self.scan_stmts_for_var_hint(bname, &body.stmts, body.tail.as_deref(), None)
                {
                    return Some(item_ty);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                let elem_ty = self.infer_for_iter_elem_ty(iter, false).or_else(|| {
                    if let ExprKind::Range {
                        start: Some(lo),
                        end: Some(hi),
                        ..
                    } = &iter.kind
                        && is_untyped_int_expr(lo)
                        && is_untyped_int_expr(hi)
                    {
                        Some(TY_I32)
                    } else {
                        None
                    }
                });
                if let Some(et) = elem_ty {
                    self.push_pat_hint_bindings(pat, et, name);
                }
                let res = self.infer_iter_item_hint_from_uses(
                    name,
                    &body.stmts,
                    body.tail.as_deref(),
                    None,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if let Some(t) = self.scan_expr_for_iter_item_use(name, scrutinee) {
                    return Some(t);
                }
                let sty = self.quick_infer_expr_ty(scrutinee);
                for a in arms {
                    if pat_binds_name(&a.pat, name) {
                        continue;
                    }
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&a.pat, st, name);
                    }
                    let res = self.scan_expr_for_iter_item_use(name, &a.body);
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref();
                if method == "collect"
                    && args.is_empty()
                    && ty_args.len() == 1
                    && is_var_path(receiver, name)
                    && let GenericArg::Type(te) = &ty_args[0]
                    && !type_expr_has_infer(te)
                    && let Ok(cty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    && let Some(item_ty) = self.extract_collect_item_ty(cty, expr.span)
                {
                    return Some(item_ty);
                }
                if method == "chain" && args.len() == 1 {
                    if Self::is_iter_chain_of(&args[0], name)
                        && let Some(ih) = self
                            .rpit_iter_item
                            .or_else(|| self.infer_for_iter_elem_ty(receiver, false))
                    {
                        return Some(ih);
                    }
                    if Self::is_iter_chain_of(receiver, name) {
                        if let Some(ih) = self
                            .rpit_iter_item
                            .or_else(|| self.infer_for_iter_elem_ty(&args[0], false))
                        {
                            return Some(ih);
                        }
                        if let Some(ih) = self.scan_expr_for_iter_item_use(name, receiver) {
                            return Some(ih);
                        }
                    }
                }
                if Self::is_iter_chain_of(receiver, name) {
                    let is_ref_elem = matches!(
                        method.as_str(),
                        "find" | "filter" | "min_by_key" | "max_by_key" | "inspect"
                    );
                    let closure_and_param = if method == "fold" && args.len() == 2 {
                        Some((&args[1], 1usize))
                    } else if matches!(
                        method.as_str(),
                        "find"
                            | "filter"
                            | "any"
                            | "all"
                            | "min_by_key"
                            | "max_by_key"
                            | "map"
                            | "flat_map"
                            | "filter_map"
                            | "for_each"
                            | "position"
                    ) && args.len() == 1
                    {
                        Some((&args[0], 0usize))
                    } else {
                        None
                    };
                    if let Some((carg, pidx)) = closure_and_param
                        && let ExprKind::Closure {
                            params: cparams,
                            body: cbody,
                            ..
                        } = &carg.kind
                        && let Some(cp) = cparams.get(pidx)
                        && let Some(pname) = match &cp.pat.kind {
                            PatKind::Ident { name: pn, .. } => Some(pn.as_str()),
                            PatKind::Ref { inner, .. } => match &inner.kind {
                                PatKind::Ident { name: pn, .. } => Some(pn.as_str()),
                                _ => None,
                            },
                            _ => None,
                        }
                        && let Some(raw_ht) = self.scan_expr_for_var_hint(pname, cbody)
                    {
                        let ht = if is_ref_elem {
                            self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                        } else {
                            raw_ht
                        };
                        if !self.sema.types.is_unsized(ht) {
                            return Some(ht);
                        }
                    }
                }
                // Check if `name` is passed as an arg to a method whose param has an
                // `IntoIterator<Item = T>` or `Iterator<Item = T>` bound (e.g.
                // `ocx.register_obligations(obligations)`).
                if let Some(arg_idx) = args.iter().position(|a| Self::is_iter_chain_of(a, name))
                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                {
                    let deref_tid = self.sema.core_trait_id("ops", "Deref");
                    let mut cur_rty = rty;
                    let mut found_m = None;
                    let mut resolved_rty = rty;
                    for _ in 0..5 {
                        let base_rty = self.sema.types.deref_inner(cur_rty).unwrap_or(cur_rty);
                        if let Some(m) = self
                            .sema
                            .find_generic_impl_method(base_rty, method)
                            .map(|(_, isub, fd, _, fmod, _)| (isub, fd, fmod))
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(base_rty, method, None)
                                    .map(|(_, isub, fd, _, fmod, _)| (isub, fd, fmod))
                            })
                        {
                            found_m = Some(m);
                            resolved_rty = base_rty;
                            break;
                        }
                        let next = self
                            .sema
                            .box_inner_ty(base_rty)
                            .or_else(|| self.sema.rc_inner_ty(base_rty))
                            .or_else(|| {
                                deref_tid.and_then(|dtid| {
                                    self.sema.resolve_assoc_type(base_rty, Some(dtid), "Target")
                                })
                            });
                        let Some(nt) = next else {
                            break;
                        };
                        if nt == cur_rty || nt == base_rty {
                            break;
                        }
                        cur_rty = nt;
                    }
                    if let Some((isub, fd, fmod)) = found_m
                        && !(method == "extend" && self.sema.is_string_ty(resolved_rty))
                        && let Some(FnParam::Typed { ty: pte, .. }) = fd.params.get(arg_idx + 1)
                        && let Some(item_te) = match &pte.kind {
                            TypeExprKind::ImplTrait(__it) => {
                                let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                                assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                    (an == "Item"
                                        && matches!(
                                            bp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ))
                                    .then(|| ate.clone())
                                })
                            }
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fd.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name: gname,
                                            assoc_bounds,
                                            ..
                                        } = __tp.as_ref()
                                            && *gname == psegs[0] =>
                                    {
                                        assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                            (an == "Item"
                                                && matches!(
                                                    bp.last().map(String::as_str),
                                                    Some("IntoIterator" | "Iterator")
                                                ))
                                            .then(|| ate.clone())
                                        })
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        }
                        && let Some(item_ty) = self.try_resolve_under(
                            &item_te,
                            fmod,
                            Some(resolved_rty),
                            Some(&isub),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                        && !self.sema.types.is_unsized(item_ty)
                    {
                        return Some(item_ty);
                    }
                }
                self.scan_expr_for_iter_item_use(name, receiver)
                    .or_else(|| {
                        args.iter()
                            .find_map(|a| self.scan_expr_for_iter_item_use(name, a))
                    })
            }
            ExprKind::Call { callee, args } => {
                if let Some(arg_idx) = args.iter().position(|a| Self::is_iter_chain_of(a, name))
                    && let ExprKind::Path { segs, .. } = &callee.kind
                {
                    let found_fn = if let Some(gfid) =
                        self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    {
                        let gf = &self.sema.generic_fns[gfid.0 as usize];
                        Some((gf.decl.clone(), gf.mod_id, None, None))
                    } else if segs.len() >= 2
                        && let Some(pty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some((_, isub, fd, _, fmod, _)) = self
                            .sema
                            .find_generic_impl_method(pty, segs.last().unwrap())
                            .or_else(|| {
                                self.sema
                                    .find_trait_impl_method(pty, segs.last().unwrap(), None)
                            })
                    {
                        Some((fd, fmod, Some(pty), Some(isub)))
                    } else {
                        None
                    };
                    if let Some((fd, fmod, fn_self, isub)) = found_fn
                        && let Some(FnParam::Typed { ty: pte, .. }) = fd.params.get(arg_idx)
                        && let Some(item_te) = match &pte.kind {
                            TypeExprKind::ImplTrait(__it) => {
                                let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                                assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                    (an == "Item"
                                        && matches!(
                                            bp.last().map(String::as_str),
                                            Some("IntoIterator" | "Iterator")
                                        ))
                                    .then(|| ate.clone())
                                })
                            }
                            TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } if psegs.len() == 1 && pargs.is_empty() => {
                                fd.generics.iter().find_map(|gp| match gp {
                                    GenericParam::Type(__tp)
                                        if let TypeGenericParam {
                                            name: gname,
                                            assoc_bounds,
                                            ..
                                        } = __tp.as_ref()
                                            && *gname == psegs[0] =>
                                    {
                                        assoc_bounds.iter().find_map(|(bp, an, ate)| {
                                            (an == "Item"
                                                && matches!(
                                                    bp.last().map(String::as_str),
                                                    Some("IntoIterator" | "Iterator")
                                                ))
                                            .then(|| ate.clone())
                                        })
                                    }
                                    _ => None,
                                })
                            }
                            _ => None,
                        }
                        && let Some(item_ty) = self.try_resolve_under(
                            &item_te,
                            fmod,
                            fn_self,
                            isub.as_ref(),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                        && !self.sema.types.is_unsized(item_ty)
                    {
                        return Some(item_ty);
                    }
                }
                self.scan_expr_for_iter_item_use(name, callee).or_else(|| {
                    args.iter()
                        .find_map(|a| self.scan_expr_for_iter_item_use(name, a))
                })
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|p| pat_binds_name(&p.pat, name)) {
                    return None;
                }
                let mark = self.hint_env.len();
                for p in params {
                    if let Some(te) = &p.ty
                        && !type_expr_has_infer(te)
                        && let Ok(pty) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&p.pat, pty, name);
                    }
                }
                let res = self.scan_expr_for_iter_item_use(name, body);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { fields, base, .. } = __sl.as_ref();
                fields
                    .iter()
                    .find_map(|(_, fval)| self.scan_expr_for_iter_item_use(name, fval))
                    .or_else(|| {
                        base.as_deref()
                            .and_then(|b| self.scan_expr_for_iter_item_use(name, b))
                    })
            }
            _ => None,
        }
    }

    pub(in super::super) fn infer_collect_container_gid_from_uses(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<GenericTypeId> {
        fn scan_expr(this: &mut BodyChecker<'_>, name: &str, expr: &Expr) -> Option<GenericTypeId> {
            match &expr.kind {
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, name, inner),
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let (tpl_mod, typed_params) = {
                            let tpl = &this.sema.generic_fns[gfid.0 as usize];
                            let ps: Vec<TypeExpr> = tpl
                                .decl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty.clone()),
                                    _ => None,
                                })
                                .collect();
                            (tpl.mod_id, ps)
                        };
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if is_var_path(a, name)
                                && let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte.kind
                                && !pargs.is_empty()
                                && let Some(gid) =
                                    this.sema.resolve_generic_type_path(psegs, tpl_mod)
                            {
                                return Some(this.unwrap_generic_type_alias(gid));
                            }
                        }
                    } else if let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.len() >= 2
                        && let Some(tgid) = this
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], this.mod_id)
                        && let Some((_, imp, fdecl, _)) =
                            this.sema.find_generic_impl_for_type_template(
                                this.unwrap_generic_type_alias(tgid),
                                segs.last().unwrap(),
                            )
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
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if is_var_path(a, name)
                                && let TypeExprKind::Path {
                                    segs: psegs,
                                    args: pargs,
                                } = &pte.kind
                                && !pargs.is_empty()
                                && let Some(gid) =
                                    this.sema.resolve_generic_type_path(psegs, imp.mod_id)
                            {
                                return Some(this.unwrap_generic_type_alias(gid));
                            }
                        }
                    }
                    for a in args {
                        if let Some(g) = scan_expr(this, name, a) {
                            return Some(g);
                        }
                    }
                    None
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if let Some(rty_raw) = this.quick_infer_expr_ty(receiver) {
                        let rty = this.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                        if let Some((_, _, fdecl, _, fn_mod, _)) = this
                            .sema
                            .find_generic_impl_method(rty, method)
                            .or_else(|| this.sema.find_trait_impl_method(rty, method, None))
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
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if is_var_path(a, name)
                                    && let TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } = &pte.kind
                                    && !pargs.is_empty()
                                    && let Some(gid) =
                                        this.sema.resolve_generic_type_path(psegs, fn_mod)
                                {
                                    return Some(this.unwrap_generic_type_alias(gid));
                                }
                            }
                        }
                    }
                    scan_expr(this, name, receiver)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, name, a)))
                }
                ExprKind::Block { block, .. } => {
                    scan_stmts(this, name, &block.stmts, block.tail.as_deref())
                }
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body: block, .. } = __ae.as_ref();
                    scan_stmts(this, name, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(this, name, cond)
                    .or_else(|| scan_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref()))
                    .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, name, e))),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_expr(this, name, scrutinee)
                        .or_else(|| {
                            scan_stmts(this, name, &then_blk.stmts, then_blk.tail.as_deref())
                        })
                        .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, name, e)))
                }
                ExprKind::Match { scrutinee, arms } => scan_expr(this, name, scrutinee)
                    .or_else(|| arms.iter().find_map(|a| scan_expr(this, name, &a.body))),
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            name: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<GenericTypeId> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, init, .. } = __ls.as_ref();
                        if let Some(ie) = init
                            && let Some(g) = scan_expr(this, name, ie)
                        {
                            return Some(g);
                        }
                        if pat_binds_name(pat, name) {
                            return None;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(g) = scan_expr(this, name, expr) {
                            return Some(g);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| scan_expr(this, name, t))
        }
        scan_stmts(self, name, rem_stmts, tail)
    }

    pub(super) fn scan_stmts_for_iter_param_item_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        fn match_var_iter_arg(e: &Expr, var: &str) -> Option<bool> {
            let ExprKind::MethodCall(__mc) = &e.kind else {
                return None;
            };
            let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref();
            if !args.is_empty() {
                return None;
            }
            match method.as_str() {
                "into_iter" if is_var_path(receiver, var) => Some(false),
                "iter" | "iter_mut" if is_var_path(receiver, var) => Some(true),
                "copied" | "cloned" => {
                    if let ExprKind::MethodCall(__mc) = &receiver.kind
                        && let MethodCallExpr {
                            receiver: r2,
                            method: m2,
                            args: a2,
                            ..
                        } = __mc.as_ref()
                        && a2.is_empty()
                        && matches!(m2.as_str(), "iter" | "iter_mut")
                        && is_var_path(r2, var)
                    {
                        Some(false)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        fn extract_param_iter_item(
            this: &mut BodyChecker<'_>,
            fdecl: &FnDecl,
            fn_mod: usize,
            imp_subst: Option<&SubstEnv>,
            arg_idx: usize,
            is_method: bool,
            is_ref: bool,
        ) -> Option<TypeId> {
            let param_idx = if is_method { arg_idx + 1 } else { arg_idx };
            let FnParam::Typed { ty: pte, .. } = fdecl.params.get(param_idx)? else {
                return None;
            };
            let item_te: Option<TypeExpr> = match &pte.kind {
                TypeExprKind::ImplTrait(__it) => {
                    let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                    assoc_bounds
                        .iter()
                        .find(|(_, an, _)| an == "Item")
                        .map(|(_, _, te)| te.clone())
                }
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    let pname = &segs[0];
                    fdecl
                        .generics
                        .iter()
                        .find_map(|gp| {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name, assoc_bounds, ..
                                } = __tp.as_ref()
                                && name == pname
                            {
                                assoc_bounds
                                    .iter()
                                    .find(|(_, an, _)| an == "Item")
                                    .map(|(_, _, te)| te.clone())
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            fdecl
                                .where_assoc_bounds
                                .iter()
                                .find_map(|(lhs, _, an, rhs)| {
                                    if an == "Item"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1 && la.is_empty() && &ls[0] == pname
                                        )
                                    {
                                        Some(rhs.clone())
                                    } else {
                                        None
                                    }
                                })
                        })
                }
                _ => None,
            };
            let ite = item_te?;
            if type_expr_has_infer(&ite) {
                return None;
            }
            if let Some(sub) = imp_subst {
                this.sema.push_subst(sub.clone());
            }
            let res = this.sema.resolve_type(&ite, fn_mod, None).ok();
            if imp_subst.is_some() {
                this.sema.pop_subst();
            }
            res.map(|t| {
                if is_ref {
                    this.sema.types.deref_inner(t).unwrap_or(t)
                } else {
                    t
                }
            })
        }
        fn scan_expr(this: &mut BodyChecker<'_>, var: &str, expr: &Expr) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    for (ai, a) in args.iter().enumerate() {
                        if let Some(is_ref) = match_var_iter_arg(a, var)
                            && let Some(mut rty) = this.quick_infer_expr_ty(receiver)
                        {
                            for _ in 0..4 {
                                if let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                    this.sema.find_generic_impl_method(rty, method)
                                    && let Some(it) = extract_param_iter_item(
                                        this,
                                        &fdecl,
                                        fn_mod,
                                        Some(&imp_subst),
                                        ai,
                                        true,
                                        is_ref,
                                    )
                                {
                                    return Some(it);
                                }
                                let next = this
                                    .sema
                                    .types
                                    .deref_inner(rty)
                                    .or_else(|| this.sema.box_inner_ty(rty));
                                if let Some(n) = next
                                    && n != rty
                                {
                                    rty = n;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    scan_expr(this, var, receiver)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, var, a)))
                }
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let tpl = this.sema.generic_fns[gfid.0 as usize].clone();
                        for (ai, a) in args.iter().enumerate() {
                            if let Some(is_ref) = match_var_iter_arg(a, var)
                                && let Some(it) = extract_param_iter_item(
                                    this, &tpl.decl, tpl.mod_id, None, ai, false, is_ref,
                                )
                            {
                                return Some(it);
                            }
                        }
                    }
                    scan_expr(this, var, callee)
                        .or_else(|| args.iter().find_map(|a| scan_expr(this, var, a)))
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, var, inner),
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body: block, .. } = __ae.as_ref();
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(this, var, cond)
                    .or_else(|| scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref()))
                    .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, var, e))),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_expr(this, var, scrutinee)
                        .or_else(|| {
                            scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                        })
                        .or_else(|| else_expr.as_deref().and_then(|e| scan_expr(this, var, e)))
                }
                ExprKind::Match { scrutinee, arms } => scan_expr(this, var, scrutinee)
                    .or_else(|| arms.iter().find_map(|a| scan_expr(this, var, &a.body))),
                ExprKind::For(__fe) => {
                    let ForExpr { iter, body, .. } = __fe.as_ref();
                    scan_expr(this, var, iter)
                        .or_else(|| scan_stmts(this, var, &body.stmts, body.tail.as_deref()))
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { cond, body, .. } = __wh.as_ref();
                    scan_expr(this, var, cond)
                        .or_else(|| scan_stmts(this, var, &body.stmts, body.tail.as_deref()))
                }
                ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                    scan_expr(this, var, v)
                }
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            var: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<TypeId> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, init, .. } = __ls.as_ref();
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(this, var, ie)
                        {
                            return Some(t);
                        }
                        if pat_binds_name(pat, var) {
                            return None;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(this, var, expr) {
                            return Some(t);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| scan_expr(this, var, t))
        }
        scan_stmts(self, var, stmts, tail)
    }

    pub(super) fn scan_stmts_for_io_byte_buf_use(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> bool {
        fn is_var_or_ref(e: &Expr, var: &str) -> bool {
            if is_var_path(e, var) {
                return true;
            }
            if let ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } = &e.kind
            {
                return is_var_path(expr, var);
            }
            false
        }
        fn param_has_io_bound(fdecl: &FnDecl, param_idx: usize) -> bool {
            let Some(FnParam::Typed { ty: pte, .. }) = fdecl.params.get(param_idx) else {
                return false;
            };
            let inner = match &pte.kind {
                TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                _ => pte,
            };
            let has_io_path = |segs: &[String]| {
                matches!(
                    segs.last().map(String::as_str),
                    Some("Write" | "Read" | "Seek" | "BufRead")
                )
            };
            match &inner.kind {
                TypeExprKind::ImplTrait(__it) => {
                    let ImplTraitTypeExpr { bounds, .. } = __it.as_ref();
                    bounds.iter().any(|b| has_io_path(b))
                }
                TypeExprKind::DynTrait(__dt) => {
                    let DynTraitTypeExpr { path, .. } = __dt.as_ref();
                    has_io_path(path)
                }
                TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                    let pname = &segs[0];
                    fdecl.generics.iter().any(|gp| {
                        matches!(gp, GenericParam::Type(__tp)
                            if { let TypeGenericParam { name, trait_bounds, .. } = __tp.as_ref(); name == pname && trait_bounds.iter().any(|b| has_io_path(b)) })
                    }) || fdecl.where_trait_bounds.iter().any(|(lhs, bp, _)| {
                        has_io_path(bp)
                            && matches!(&lhs.kind, TypeExprKind::Path { segs: ls, args: la }
                                if ls.len() == 1 && la.is_empty() && &ls[0] == pname)
                    })
                }
                _ => false,
            }
        }
        fn scan_expr(this: &mut BodyChecker<'_>, var: &str, expr: &Expr) -> bool {
            match &expr.kind {
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let decl = this.sema.generic_fns[gfid.0 as usize].decl.clone();
                        for (ai, a) in args.iter().enumerate() {
                            if is_var_or_ref(a, var) && param_has_io_bound(&decl, ai) {
                                return true;
                            }
                        }
                    }
                    scan_expr(this, var, callee) || args.iter().any(|a| scan_expr(this, var, a))
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_var_path(receiver, var)
                        && matches!(
                            method.as_str(),
                            "write"
                                | "write_all"
                                | "write_fmt"
                                | "write_vectored"
                                | "flush"
                                | "read"
                                | "read_exact"
                                | "read_to_end"
                                | "read_to_string"
                                | "seek"
                                | "stream_position"
                        )
                    {
                        return true;
                    }
                    for (ai, a) in args.iter().enumerate() {
                        if is_var_or_ref(a, var)
                            && let Some(mut rty) = this.quick_infer_expr_ty(receiver)
                        {
                            for _ in 0..4 {
                                if let Some((_, _, fdecl, ..)) =
                                    this.sema.find_generic_impl_method(rty, method)
                                    && param_has_io_bound(&fdecl, ai + 1)
                                {
                                    return true;
                                }
                                let next = this
                                    .sema
                                    .types
                                    .deref_inner(rty)
                                    .or_else(|| this.sema.box_inner_ty(rty));
                                if let Some(n) = next
                                    && n != rty
                                {
                                    rty = n;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                    scan_expr(this, var, receiver) || args.iter().any(|a| scan_expr(this, var, a))
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, var, inner),
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body: block, .. } = __ae.as_ref();
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    scan_expr(this, var, cond)
                        || scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                        || else_expr
                            .as_deref()
                            .is_some_and(|e| scan_expr(this, var, e))
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_expr(this, var, scrutinee)
                        || scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                        || else_expr
                            .as_deref()
                            .is_some_and(|e| scan_expr(this, var, e))
                }
                ExprKind::Match { scrutinee, arms } => {
                    scan_expr(this, var, scrutinee)
                        || arms.iter().any(|a| scan_expr(this, var, &a.body))
                }
                ExprKind::For(__fe) => {
                    let ForExpr { iter, body, .. } = __fe.as_ref();
                    scan_expr(this, var, iter)
                        || scan_stmts(this, var, &body.stmts, body.tail.as_deref())
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { cond, body, .. } = __wh.as_ref();
                    scan_expr(this, var, cond)
                        || scan_stmts(this, var, &body.stmts, body.tail.as_deref())
                }
                _ => false,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            var: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> bool {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, init, .. } = __ls.as_ref();
                        if let Some(ie) = init
                            && scan_expr(this, var, ie)
                        {
                            return true;
                        }
                        if pat_binds_name(pat, var) {
                            return false;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if scan_expr(this, var, expr) {
                            return true;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.is_some_and(|t| scan_expr(this, var, t))
        }
        scan_stmts(self, var, stmts, tail)
    }

    pub(super) fn scan_stmts_for_index_key_ty(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        fn scan_expr(
            this: &mut BodyChecker<'_>,
            name: &str,
            expr: &Expr,
            default_nums: bool,
        ) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::Index { base, index } => {
                    if is_var_path(base, name)
                        && !expr_mentions_ident(index, name)
                        && let Some(t) = this.quick_infer_expr_ty_ex(index, default_nums)
                        && !this.sema.types.is_unsized(t)
                    {
                        return Some(t);
                    }
                    scan_expr(this, name, base, default_nums)
                        .or_else(|| scan_expr(this, name, index, default_nums))
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_var_path(receiver, name)
                        && matches!(method.as_str(), "get" | "get_mut")
                        && args.len() == 1
                        && !expr_mentions_ident(&args[0], name)
                        && let Some(t) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(t)
                    {
                        return Some(t);
                    }
                    scan_expr(this, name, receiver, default_nums).or_else(|| {
                        args.iter()
                            .find_map(|a| scan_expr(this, name, a, default_nums))
                    })
                }
                ExprKind::Call { callee, args } => scan_expr(this, name, callee, default_nums)
                    .or_else(|| {
                        for (ai, a) in args.iter().enumerate() {
                            if let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &a.kind
                            {
                                let mark = this.hint_env.len();
                                for cp in cparams {
                                    if let Some(te) = &cp.ty
                                        && !super::super::type_expr_has_infer(te)
                                        && let Ok(rt) =
                                            this.sema.resolve_type(te, this.mod_id, this.self_ty)
                                    {
                                        this.push_pat_hint_bindings(&cp.pat, rt, name);
                                    }
                                }
                                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                                    && __pa.parent_ty_args().is_empty()
                                {
                                    let fn_info: Option<(Vec<TypeExpr>, Vec<GenericParam>, usize)> =
                                        this.sema.resolve_generic_fn_path(segs, this.mod_id).map(
                                            |gfid| {
                                                let tpl = &this.sema.generic_fns[gfid.0 as usize];
                                                let ptes = tpl
                                                    .decl
                                                    .params
                                                    .iter()
                                                    .filter_map(|p| match p {
                                                        FnParam::Typed { ty, .. } => {
                                                            Some(ty.clone())
                                                        }
                                                        _ => None,
                                                    })
                                                    .collect();
                                                (ptes, tpl.decl.generics.clone(), tpl.mod_id)
                                            },
                                        );
                                    if let Some((ptes, fg, fmod)) = fn_info
                                        && let Some(pte) = ptes.get(ai)
                                    {
                                        let fb_opt = match &pte.kind {
                                            TypeExprKind::ImplFn(fb) => Some(fb.as_ref().clone()),
                                            TypeExprKind::Path { segs: ps, args: pa }
                                                if ps.len() == 1 && pa.is_empty() =>
                                            {
                                                fg.iter().find_map(|gp| match gp {
                                                    GenericParam::Type(__tp)
                                                        if let TypeGenericParam {
                                                            name: gn,
                                                            fn_bound: Some(fb),
                                                            ..
                                                        } = __tp.as_ref()
                                                            && gn == &ps[0] =>
                                                    {
                                                        Some(fb.clone())
                                                    }
                                                    _ => None,
                                                })
                                            }
                                            _ => None,
                                        };
                                        if let Some(fb) = fb_opt {
                                            for (cp, fbp) in cparams.iter().zip(fb.params.iter()) {
                                                if cp.ty.is_none()
                                                    && let Ok(rt) =
                                                        this.sema.resolve_type(fbp, fmod, None)
                                                {
                                                    this.push_pat_hint_bindings(&cp.pat, rt, name);
                                                }
                                            }
                                        }
                                    }
                                }
                                let res = scan_expr(this, name, cbody, default_nums);
                                this.hint_env.truncate(mark);
                                if res.is_some() {
                                    return res;
                                }
                            } else if let Some(t) = scan_expr(this, name, a, default_nums) {
                                return Some(t);
                            }
                        }
                        None
                    }),
                ExprKind::Assign { lhs, rhs }
                | ExprKind::CompoundAssign { lhs, rhs, .. }
                | ExprKind::Binary { lhs, rhs, .. } => scan_expr(this, name, lhs, default_nums)
                    .or_else(|| scan_expr(this, name, rhs, default_nums)),
                ExprKind::Unary { expr: inner, .. }
                | ExprKind::Try(inner)
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => scan_expr(this, name, inner, default_nums),
                ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                    scan_expr(this, name, v, default_nums)
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => es
                    .iter()
                    .find_map(|e| scan_expr(this, name, e, default_nums)),
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => scan_stmts(
                    this,
                    name,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body: block, .. } = __ae.as_ref();
                    scan_stmts(
                        this,
                        name,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::For(__fe) => {
                    let ForExpr {
                        pat, iter, body, ..
                    } = __fe.as_ref();
                    if let Some(t) = scan_expr(this, name, iter, default_nums) {
                        return Some(t);
                    }
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                    let mark = this.hint_env.len();
                    if let Some(et) = this.infer_for_iter_elem_ty(iter, default_nums) {
                        this.push_pat_hint_bindings(pat, et, name);
                    }
                    let res =
                        scan_stmts(this, name, &body.stmts, body.tail.as_deref(), default_nums);
                    this.hint_env.truncate(mark);
                    res
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(this, name, cond, default_nums)
                    .or_else(|| {
                        scan_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            default_nums,
                        )
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| scan_expr(this, name, e, default_nums))
                    }),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
                    scan_expr(this, name, scrutinee, default_nums)
                        .or_else(|| {
                            if pat_binds_name(pat, name) {
                                return None;
                            }
                            let mark = this.hint_env.len();
                            if let Some(sty) = this.quick_infer_expr_ty_ex(scrutinee, default_nums)
                            {
                                this.push_pat_hint_bindings(pat, sty, name);
                            }
                            let res = scan_stmts(
                                this,
                                name,
                                &then_blk.stmts,
                                then_blk.tail.as_deref(),
                                default_nums,
                            );
                            this.hint_env.truncate(mark);
                            res
                        })
                        .or_else(|| {
                            else_expr
                                .as_deref()
                                .and_then(|e| scan_expr(this, name, e, default_nums))
                        })
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { cond, body, .. } = __wh.as_ref();
                    scan_expr(this, name, cond, default_nums).or_else(|| {
                        scan_stmts(this, name, &body.stmts, body.tail.as_deref(), default_nums)
                    })
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr {
                        pat,
                        scrutinee,
                        body,
                        ..
                    } = __wl.as_ref();
                    scan_expr(this, name, scrutinee, default_nums).or_else(|| {
                        if pat_binds_name(pat, name) {
                            return None;
                        }
                        scan_stmts(this, name, &body.stmts, body.tail.as_deref(), default_nums)
                    })
                }
                ExprKind::Match { scrutinee, arms } => {
                    scan_expr(this, name, scrutinee, default_nums).or_else(|| {
                        let sty = this.quick_infer_expr_ty_ex(scrutinee, default_nums);
                        arms.iter().find_map(|a| {
                            if pat_binds_name(&a.pat, name) {
                                return None;
                            }
                            let mark = this.hint_env.len();
                            if let Some(st) = sty {
                                this.push_pat_hint_bindings(&a.pat, st, name);
                            }
                            let res = a
                                .guard
                                .as_ref()
                                .and_then(|g| scan_expr(this, name, g, default_nums))
                                .or_else(|| {
                                    if let Some(g) = &a.guard {
                                        this.push_cond_let_bindings(g, name);
                                    }
                                    scan_expr(this, name, &a.body, default_nums)
                                });
                            this.hint_env.truncate(mark);
                            res
                        })
                    })
                }
                ExprKind::Closure { params, body, .. } => {
                    if params.iter().any(|p| pat_binds_name(&p.pat, name)) {
                        None
                    } else {
                        scan_expr(this, name, body, default_nums)
                    }
                }
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            name: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            default_nums: bool,
        ) -> Option<TypeId> {
            let mark = this.hint_env.len();
            let mut found = None;
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(this, name, ie, default_nums)
                        {
                            found = Some(t);
                            break;
                        }
                        if pat_binds_name(pat, name) {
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
                                    let dn = default_nums
                                        && !super::super::ast_util::expr_has_untyped_num_lit(ie);
                                    this.quick_infer_expr_ty_ex(ie, dn)
                                })
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, name);
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(this, name, expr, default_nums) {
                            found = Some(t);
                            break;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if found.is_none()
                && let Some(t) = tail
            {
                found = scan_expr(this, name, t, default_nums);
            }
            this.hint_env.truncate(mark);
            found
        }
        scan_stmts(self, name, stmts, tail, default_nums)
    }

    pub(super) fn scan_stmts_for_indexed_elem_ty(
        &mut self,
        name: &str,
        init_elem: &Expr,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let is_empty_vec = matches!(
            &init_elem.kind,
            ExprKind::Call { callee, args }
                if args.is_empty()
                    && matches!(&callee.kind, ExprKind::Path { segs, .. }
                        if segs.len() >= 2
                            && segs[segs.len() - 2] == "Vec"
                            && segs.last().map(String::as_str) == Some("new"))
        ) || matches!(
            &init_elem.kind,
            ExprKind::Block { block, .. }
                if block.tail.as_deref().is_some_and(|t| {
                    is_var_path(t, "__v")
                        || is_var_path(t, "__vec_lit")
                        || is_var_path(t, "__vec_buf")
                })
        );
        let is_none_lit = matches!(
            &init_elem.kind,
            ExprKind::Path { segs, args: __pa }
                if __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.last().map(String::as_str) == Some("None")
        );
        let set_ctor_raw_gid: Option<GenericTypeId> = if !is_empty_vec
            && !is_none_lit
            && let ExprKind::Call { callee, args } = &init_elem.kind
            && args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && matches!(
                segs.last().map(String::as_str),
                Some("new" | "default" | "with_capacity")
            )
            && let Some(rg) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
        {
            let ug = self.unwrap_generic_type_alias(rg);
            matches!(
                self.sema.generic_types[ug.0 as usize].name.as_str(),
                "HashSet" | "IndexSet" | "BTreeSet" | "UnordSet"
            )
            .then_some(rg)
        } else {
            None
        };
        #[derive(Clone, Copy)]
        enum GenericAssign {
            Off,
            Any,
            Int,
            Float,
        }
        let is_generic_assign = if !is_empty_vec && !is_none_lit && set_ctor_raw_gid.is_none() {
            if is_untyped_int_expr(init_elem) {
                GenericAssign::Int
            } else if is_untyped_float_expr(init_elem) {
                GenericAssign::Float
            } else {
                GenericAssign::Any
            }
        } else {
            GenericAssign::Off
        };
        #[allow(clippy::too_many_arguments)]
        fn scan_expr(
            this: &mut BodyChecker<'_>,
            name: &str,
            expr: &Expr,
            is_empty_vec: bool,
            is_none_lit: bool,
            set_ctor_raw_gid: Option<GenericTypeId>,
            is_generic_assign: GenericAssign,
            default_nums: bool,
        ) -> Option<TypeId> {
            match &expr.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_empty_vec
                        && method == "push"
                        && args.len() == 1
                        && let ExprKind::Index { base, .. } = &receiver.kind
                        && is_var_path(base, name)
                        && let Some(et) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(et)
                        && let Some(vgid) = this.sema.core_vec_gid()
                        && let Ok(vt) = this.sema.instantiate_generic_type_mono(
                            vgid,
                            vec![MonoArg::Type(et)],
                            expr.span,
                        )
                    {
                        return Some(vt);
                    }
                    if is_none_lit
                        && matches!(
                            method.as_str(),
                            "get_or_insert" | "get_or_insert_with" | "insert" | "replace"
                        )
                        && args.len() == 1
                        && let ExprKind::Index { base, .. } = &receiver.kind
                        && is_var_path(base, name)
                        && let Some(ogid) = this.sema.core_option_gid()
                    {
                        let inner_ty = if method == "get_or_insert_with" {
                            match &args[0].kind {
                                ExprKind::Closure { body, .. } => {
                                    this.quick_infer_expr_ty_ex(body, default_nums)
                                }
                                _ => this
                                    .quick_infer_expr_ty_ex(&args[0], default_nums)
                                    .and_then(|ft| match this.sema.types.get(ft) {
                                        TypeKind::FnPtr(fp) => Some(fp.ret),
                                        _ => None,
                                    }),
                            }
                        } else {
                            this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        };
                        if let Some(et) = inner_ty
                            && !this.sema.types.is_unsized(et)
                            && let Ok(ot) = this.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(ot);
                        }
                    }
                    if let Some(raw_sgid) = set_ctor_raw_gid
                        && method == "insert"
                        && args.len() == 1
                        && let ExprKind::Index { base, .. } = &receiver.kind
                        && is_var_path(base, name)
                        && let Some(et) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(et)
                    {
                        let eff_sgid = this.unwrap_generic_type_alias(raw_sgid);
                        if raw_sgid != eff_sgid
                            && this.sema.generic_types[raw_sgid.0 as usize].generics.len() == 1
                            && let Ok(st) = this.sema.instantiate_generic_type_mono(
                                raw_sgid,
                                vec![MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(st);
                        }
                        if this.sema.generic_types[eff_sgid.0 as usize].generics.len() == 1
                            && let Ok(st) = this.sema.instantiate_generic_type_mono(
                                eff_sgid,
                                vec![MonoArg::Type(et)],
                                expr.span,
                            )
                        {
                            return Some(st);
                        }
                    }
                    scan_expr(
                        this,
                        name,
                        receiver,
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                    .or_else(|| {
                        args.iter().find_map(|a| {
                            scan_expr(
                                this,
                                name,
                                a,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        })
                    })
                }
                ExprKind::Assign { lhs, rhs } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                    if is_none_lit
                        && let ExprKind::Index { base, .. } = &lhs.kind
                        && is_var_path(base, name)
                        && let ExprKind::Call { callee, args } = &rhs.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(it) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(it)
                        && let Some(ogid) = this.sema.core_option_gid()
                        && let Ok(ot) = this.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(it)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                    if !matches!(is_generic_assign, GenericAssign::Off)
                        && let ExprKind::Index { base, .. } = &lhs.kind
                        && is_var_path(base, name)
                        && !expr_mentions_ident(rhs, name)
                        && let Some(rt) = this.quick_infer_expr_ty_ex(rhs, default_nums)
                        && !this.sema.types.is_unsized(rt)
                        && match is_generic_assign {
                            GenericAssign::Int => this.sema.types.is_int(rt),
                            GenericAssign::Float => this.sema.types.is_float(rt),
                            GenericAssign::Any => true,
                            GenericAssign::Off => false,
                        }
                    {
                        return Some(rt);
                    }
                    scan_expr(
                        this,
                        name,
                        lhs,
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                    .or_else(|| {
                        scan_expr(
                            this,
                            name,
                            rhs,
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        )
                    })
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => scan_stmts(
                    this,
                    name,
                    &block.stmts,
                    block.tail.as_deref(),
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                ),
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body: block, .. } = __ae.as_ref();
                    scan_stmts(
                        this,
                        name,
                        &block.stmts,
                        block.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                }
                ExprKind::For(__fe) => {
                    let ForExpr {
                        pat, iter, body, ..
                    } = __fe.as_ref();
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                    let mark = this.hint_env.len();
                    if let Some(et) = this.infer_for_iter_elem_ty(iter, default_nums) {
                        this.push_pat_hint_bindings(pat, et, name);
                    }
                    let res = scan_stmts(
                        this,
                        name,
                        &body.stmts,
                        body.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    );
                    this.hint_env.truncate(mark);
                    res
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => scan_expr(
                    this,
                    name,
                    cond,
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                )
                .or_else(|| {
                    scan_stmts(
                        this,
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                })
                .or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        scan_expr(
                            this,
                            name,
                            e,
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        )
                    })
                }),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        pat,
                        scrutinee,
                        then_blk,
                        else_expr,
                    } = __il.as_ref();
                    let r = if pat_binds_name(pat, name) {
                        None
                    } else {
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty_ex(scrutinee, default_nums) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        let res = scan_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        );
                        this.hint_env.truncate(mark);
                        res
                    };
                    r.or_else(|| {
                        else_expr.as_deref().and_then(|e| {
                            scan_expr(
                                this,
                                name,
                                e,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        })
                    })
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body, .. } = __wh.as_ref();
                    scan_stmts(
                        this,
                        name,
                        &body.stmts,
                        body.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body, .. } = __wl.as_ref();
                    scan_stmts(
                        this,
                        name,
                        &body.stmts,
                        body.tail.as_deref(),
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    )
                }
                ExprKind::Match { scrutinee, arms } => {
                    if is_none_lit
                        && let ExprKind::Index { base, .. } = &scrutinee.kind
                        && is_var_path(base, name)
                    {
                        for a in arms {
                            if let PatKind::Ident {
                                name: alias,
                                subpat: Some(sp),
                                ..
                            } = &a.pat.kind
                                && (matches!(
                                    &sp.kind,
                                    PatKind::Path(p) if p.last().map(String::as_str) == Some("None")
                                ) || matches!(
                                    &sp.kind,
                                    PatKind::Ident { name: sn, subpat: None, .. } if sn == "None"
                                ))
                                && let Some(ot) =
                                    find_deref_some_assign(this, alias, &a.body, default_nums)
                            {
                                return Some(ot);
                            }
                        }
                    }
                    arms.iter().find_map(|a| {
                        if pat_binds_name(&a.pat, name) {
                            None
                        } else {
                            scan_expr(
                                this,
                                name,
                                &a.body,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        }
                    })
                }
                ExprKind::Unary { expr: inner, .. } | ExprKind::Try(inner) => scan_expr(
                    this,
                    name,
                    inner,
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                ),
                ExprKind::Closure { params, body, .. } => {
                    if params.iter().any(|cp| pat_binds_name(&cp.pat, name)) {
                        return None;
                    }
                    let mark = this.hint_env.len();
                    for cp in params {
                        if let Some(te) = &cp.ty
                            && !type_expr_has_infer(te)
                            && let Ok(pt) = this.sema.resolve_type(te, this.mod_id, this.self_ty)
                        {
                            this.push_pat_hint_bindings(&cp.pat, pt, name);
                        }
                    }
                    let res = scan_expr(
                        this,
                        name,
                        body,
                        is_empty_vec,
                        is_none_lit,
                        set_ctor_raw_gid,
                        is_generic_assign,
                        default_nums,
                    );
                    this.hint_env.truncate(mark);
                    res
                }
                _ => None,
            }
        }
        fn find_deref_some_assign(
            this: &mut BodyChecker<'_>,
            alias: &str,
            e: &Expr,
            default_nums: bool,
        ) -> Option<TypeId> {
            match &e.kind {
                ExprKind::Assign { lhs, rhs } => {
                    if let ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: inner,
                    } = &lhs.kind
                        && is_var_path(inner, alias)
                        && let ExprKind::Call { callee, args } = &rhs.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Some")
                        && let Some(it) = this.quick_infer_expr_ty_ex(&args[0], default_nums)
                        && !this.sema.types.is_unsized(it)
                        && let Some(ogid) = this.sema.core_option_gid()
                        && let Ok(ot) = this.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(it)],
                            e.span,
                        )
                    {
                        return Some(ot);
                    }
                    None
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    find_deref_some_assign_stmts(
                        this,
                        alias,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    find_deref_some_assign_stmts(
                        this,
                        alias,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body: block, .. } = __wl.as_ref();
                    find_deref_some_assign_stmts(
                        this,
                        alias,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body: block, .. } = __fe.as_ref();
                    find_deref_some_assign_stmts(
                        this,
                        alias,
                        &block.stmts,
                        block.tail.as_deref(),
                        default_nums,
                    )
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => find_deref_some_assign_stmts(
                    this,
                    alias,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                )
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|ee| find_deref_some_assign(this, alias, ee, default_nums))
                }),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    find_deref_some_assign_stmts(
                        this,
                        alias,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        default_nums,
                    )
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|ee| find_deref_some_assign(this, alias, ee, default_nums))
                    })
                }
                ExprKind::Match { arms, .. } => arms.iter().find_map(|a| {
                    if pat_binds_name(&a.pat, alias) {
                        None
                    } else {
                        find_deref_some_assign(this, alias, &a.body, default_nums)
                    }
                }),
                _ => None,
            }
        }
        fn find_deref_some_assign_stmts(
            this: &mut BodyChecker<'_>,
            alias: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            default_nums: bool,
        ) -> Option<TypeId> {
            let mark = this.hint_env.len();
            let mut found = None;
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr: se, .. } => {
                        if let Some(t) = find_deref_some_assign(this, alias, se, default_nums) {
                            found = Some(t);
                            break;
                        }
                    }
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                        if let Some(ie) = init
                            && let Some(t) = find_deref_some_assign(this, alias, ie, default_nums)
                        {
                            found = Some(t);
                            break;
                        }
                        if pat_binds_name(pat, alias) {
                            break;
                        }
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                            })
                            .or_else(|| {
                                init.as_ref()
                                    .and_then(|ie| this.quick_infer_expr_ty_ex(ie, default_nums))
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, alias);
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if found.is_none() {
                found = tail.and_then(|t| find_deref_some_assign(this, alias, t, default_nums));
            }
            this.hint_env.truncate(mark);
            found
        }
        #[allow(clippy::too_many_arguments)]
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            name: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            is_empty_vec: bool,
            is_none_lit: bool,
            set_ctor_raw_gid: Option<GenericTypeId>,
            is_generic_assign: GenericAssign,
            default_nums: bool,
        ) -> Option<TypeId> {
            let mark = this.hint_env.len();
            let mut found = None;
            for (si, st) in stmts.iter().enumerate() {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                        if !matches!(is_generic_assign, GenericAssign::Off)
                            && let PatKind::Ident {
                                name: alias,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(Expr {
                                kind: ExprKind::Index { base, .. },
                                ..
                            }) = init
                            && is_var_path(base, name)
                            && let Some(vt) =
                                this.scan_stmts_for_var_hint(alias, &stmts[si + 1..], tail, None)
                            && !this.sema.types.is_unsized(vt)
                        {
                            found = Some(vt);
                            break;
                        }
                        if is_none_lit
                            && let PatKind::Ident {
                                name: alias,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(Expr {
                                kind:
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOfMut,
                                        expr: idx_e,
                                    },
                                ..
                            }) = init
                            && let ExprKind::Index { base, .. } = &idx_e.kind
                            && is_var_path(base, name)
                            && let Some(ot) = find_deref_some_assign_stmts(
                                this,
                                alias,
                                &stmts[si + 1..],
                                tail,
                                default_nums,
                            )
                        {
                            found = Some(ot);
                            break;
                        }
                        if let Some(Expr {
                            kind:
                                ExprKind::Closure {
                                    params: cparams,
                                    body: cbody,
                                    ..
                                },
                            ..
                        }) = init
                            && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                        {
                            let cmark = this.hint_env.len();
                            let inferred_ps = if cparams
                                .iter()
                                .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer))
                                && let PatKind::Ident {
                                    name: cname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && cname != name
                            {
                                let known_ph: Vec<Option<TypeId>> = cparams
                                    .iter()
                                    .map(|cp| {
                                        cp.ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                this.sema
                                                    .resolve_type(te, this.mod_id, this.self_ty)
                                                    .ok()
                                            })
                                    })
                                    .collect();
                                let saved_kph = core::mem::replace(
                                    &mut this.closure_known_param_hints,
                                    known_ph,
                                );
                                let res = this
                                    .infer_closure_sig_hint(cname, &stmts[si + 1..], tail, None)
                                    .map(|(ps, _)| ps);
                                this.closure_known_param_hints = saved_kph;
                                res
                            } else {
                                None
                            };
                            for (pi, cp) in cparams.iter().enumerate() {
                                let pty = cp
                                    .ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        inferred_ps.as_ref().and_then(|ps| ps.get(pi).copied())
                                    });
                                if let Some(pt) = pty {
                                    this.push_pat_hint_bindings(&cp.pat, pt, name);
                                }
                            }
                            let ct = scan_expr(
                                this,
                                name,
                                cbody,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            );
                            this.hint_env.truncate(cmark);
                            if let Some(t) = ct {
                                found = Some(t);
                                break;
                            }
                        }
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(
                                this,
                                name,
                                ie,
                                is_empty_vec,
                                is_none_lit,
                                set_ctor_raw_gid,
                                is_generic_assign,
                                default_nums,
                            )
                        {
                            found = Some(t);
                            break;
                        }
                        if pat_binds_name(pat, name) {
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
                                    let dn = default_nums
                                        && !super::super::ast_util::expr_has_untyped_num_lit(ie);
                                    this.quick_infer_expr_ty_ex(ie, dn)
                                })
                            })
                            .or_else(|| {
                                if this.ctor_hint_depth < 3
                                    && let PatKind::Ident {
                                        name: vname,
                                        subpat: None,
                                        ..
                                    } = &pat.kind
                                    && vname != name
                                    && let Some(ie) = init
                                {
                                    this.infer_collection_ctor_hint(
                                        vname,
                                        ie,
                                        &stmts[si + 1..],
                                        tail,
                                        None,
                                        default_nums,
                                    )
                                } else {
                                    None
                                }
                            });
                        if let Some(bt) = bty {
                            this.push_pat_hint_bindings(pat, bt, name);
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(
                            this,
                            name,
                            expr,
                            is_empty_vec,
                            is_none_lit,
                            set_ctor_raw_gid,
                            is_generic_assign,
                            default_nums,
                        ) {
                            found = Some(t);
                            break;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            if found.is_none()
                && let Some(t) = tail
            {
                found = scan_expr(
                    this,
                    name,
                    t,
                    is_empty_vec,
                    is_none_lit,
                    set_ctor_raw_gid,
                    is_generic_assign,
                    default_nums,
                );
            }
            this.hint_env.truncate(mark);
            found
        }
        scan_stmts(
            self,
            name,
            stmts,
            tail,
            is_empty_vec,
            is_none_lit,
            set_ctor_raw_gid,
            is_generic_assign,
            default_nums,
        )
    }
}
