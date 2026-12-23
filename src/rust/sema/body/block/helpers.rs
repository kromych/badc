//! Block-level type-inference predicates, worklist draining, and HIR patching helpers.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn infer_assoc_ret_trait_bounds(
        &mut self,
        ie: &Expr,
    ) -> Vec<(TraitId, Vec<TypeId>)> {
        let mut cur = ie;
        let mut unwrapped_wrapper = false;
        for _ in 0..8 {
            match &cur.kind {
                ExprKind::Block { block, .. } if block.stmts.is_empty() && block.tail.is_some() => {
                    cur = block.tail.as_deref().unwrap();
                }
                ExprKind::Try(inner) => {
                    cur = inner;
                    unwrapped_wrapper = true;
                }
                ExprKind::Match { scrutinee, arms }
                    if arms.len() == 2
                        && arms.iter().any(|a| {
                            matches!(
                                &a.pat.kind,
                                PatKind::TupleStruct(__ts)
                                    if { let TupleStructPat { path, elems, .. } = __ts.as_ref(); matches!(
                                        path.last().map(String::as_str),
                                        Some("Ok" | "Some")
                                    ) && elems.len() == 1
                                        && matches!(
                                            &elems[0].kind,
                                            PatKind::Ident { name, .. }
                                                if is_var_path(&a.body, name)
                                        ) })
                        }) =>
                {
                    cur = scrutinee;
                    unwrapped_wrapper = true;
                }
                ExprKind::MethodCall(__mc1) if let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc1.as_ref() && matches!(method.as_str(), "unwrap" | "expect") && args.len() <= 1 => {
                    cur = receiver;
                    unwrapped_wrapper = true;
                }
                _ => break,
            }
        }

        let mut cand_tids: Vec<TraitId> = Vec::new();
        let method_name: &str;
        match &cur.kind {
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver, method, ..
                } = __mc.as_ref();
                method_name = method.as_str();
                let mut rbase = receiver.as_ref();
                while let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                    expr,
                } = &rbase.kind
                {
                    rbase = expr;
                }
                if let ExprKind::Path { segs, args: __pa } = &rbase.kind
                    && segs.len() == 1
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    let rname = segs[0].as_str();
                    if let Some(hints) = self.param_trait_bound_hints.get(rname) {
                        for &(tid, _) in hints {
                            if !cand_tids.contains(&tid) {
                                cand_tids.push(tid);
                            }
                        }
                    }
                    if rname == "self"
                        && let Some(self_hints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get("Self"))
                    {
                        for &(tid, _) in self_hints {
                            if !cand_tids.contains(&tid) {
                                cand_tids.push(tid);
                            }
                        }
                    }
                }
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(tid) = self
                        .sema
                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    method_name = segs.last().unwrap().as_str();
                    cand_tids.push(tid);
                } else {
                    return Vec::new();
                }
            }
            _ => return Vec::new(),
        }
        if cand_tids.is_empty() {
            return Vec::new();
        }

        let mut expanded_tids = Vec::new();
        for tid in cand_tids {
            for stid in self.sema.collect_supertraits(tid) {
                if !expanded_tids.contains(&stid) {
                    expanded_tids.push(stid);
                }
            }
        }

        let mut out: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
        for tid in &expanded_tids {
            let ret_te_opt = self.sema.traits[tid.0 as usize]
                .decl
                .items
                .iter()
                .find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == method_name => f.ret.clone(),
                    _ => None,
                });
            let Some(mut ret_te) = ret_te_opt else {
                continue;
            };
            if unwrapped_wrapper
                && let TypeExprKind::Path { segs, args } = &ret_te.kind
                && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = args.first()
            {
                ret_te = ok_te.clone();
            }
            let assoc_name = match &ret_te.kind {
                TypeExprKind::Path { segs, args }
                    if segs.len() == 2 && segs[0] == "Self" && args.is_empty() =>
                {
                    Some(segs[1].clone())
                }
                TypeExprKind::Qualified(__qt)
                    if let QualifiedTypeExpr { self_ty, assoc, .. } = __qt.as_ref()
                        && matches!(
                            &self_ty.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                        ) =>
                {
                    Some(assoc.clone())
                }
                _ => None,
            };
            let Some(aname) = assoc_name else {
                continue;
            };
            for search_tid in &expanded_tids {
                let tr_mod = self.sema.traits[search_tid.0 as usize].mod_id;
                let tba_opt = self.sema.traits[search_tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .find_map(|it| match it {
                        TraitItem::Type {
                            name,
                            trait_bound_args,
                            ..
                        } if *name == aname => Some(trait_bound_args.clone()),
                        _ => None,
                    });
                let Some(tba) = tba_opt else {
                    continue;
                };
                for (bpath, bargs) in tba {
                    if let Some(btid) = self.sema.resolve_trait_path(&bpath, tr_mod) {
                        let mut resolved = Vec::new();
                        let mut ok = true;
                        for ga in &bargs {
                            if let GenericArg::Type(te) = ga {
                                if let Ok(rt) = self.sema.resolve_type(te, tr_mod, self.self_ty) {
                                    resolved.push(rt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if ok {
                            let pair = (btid, resolved);
                            if !out.contains(&pair) {
                                out.push(pair);
                            }
                        }
                    }
                }
            }
            if !out.is_empty() {
                break;
            }
        }
        out
    }

    #[inline(never)]
    pub(in super::super) fn drain_local_worklist(&mut self, wl_start: usize, mod_only: bool) {
        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
        loop {
            let mut batch = Vec::new();
            let mut keep_rest = Vec::new();
            if self.sema.mono_worklist.len() > wl_start {
                for pf in self.sema.mono_worklist.drain(wl_start..) {
                    if !mod_only || pf.mod_id == self.mod_id {
                        batch.push(pf);
                    } else {
                        keep_rest.push(pf);
                    }
                }
                self.sema.mono_worklist.extend(keep_rest);
            }
            if batch.is_empty() {
                break;
            }
            for pf in batch {
                let fpath = pf
                    .origin_file
                    .clone()
                    .unwrap_or_else(|| self.sema.files[pf.file.0 as usize].path.clone());
                let subst = pf.subst.clone();
                let fn_name_for_err = pf.decl.name.clone();
                let res = if let Some(s) = subst.clone() {
                    self.sema.push_subst(s);
                    let r = self.sema.check_fn_body(pf);
                    self.sema.pop_subst();
                    r
                } else {
                    self.sema.check_fn_body(pf)
                };
                match res {
                    Ok(hf) => self.sema.completed_hir_fns.push(hf),
                    Err(mut e) => {
                        if e.file.is_none() {
                            e.file = Some(fpath.clone());
                        }
                        self.sema.attach_mono_err_ctx(
                            &mut e,
                            &fpath,
                            &fn_name_for_err,
                            subst.as_ref(),
                        );
                        self.sema.errors.push(e);
                    }
                }
            }
        }
        self.sema.subst_stack = saved_subst;
    }

    pub(super) fn infer_zero_arg_closure_opt_tuple_ret(
        &mut self,
        fn_name: &str,
        cbody: &Expr,
        rem_stmts: &[Stmt],
        block_tail: Option<&Expr>,
        span: Span,
    ) -> Option<TypeId> {
        let ExprKind::Block { block: cblk, .. } = &cbody.kind else {
            return None;
        };
        let tail = cblk.tail.as_deref()?;
        let (is_some, ret_elems) = match &tail.kind {
            ExprKind::Call { callee, args }
                if args.len() == 1
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                    )
                    && let ExprKind::Tuple(es) = &args[0].kind =>
            {
                (true, es.as_slice())
            }
            _ => return None,
        };
        if !is_some || ret_elems.is_empty() {
            return None;
        }
        fn find_match_in_expr<'a>(
            e: &'a Expr,
            fn_name: &str,
            arity: usize,
        ) -> Option<(&'a [Pat], &'a Expr)> {
            if let ExprKind::Match { scrutinee, arms } = &e.kind
                && let ExprKind::Call { callee, args } = &scrutinee.kind
                && args.is_empty()
                && is_var_path(callee, fn_name)
            {
                for arm in arms {
                    if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                        && let TupleStructPat {
                            path,
                            elems: fields,
                            rest_pos: None,
                        } = __ts.as_ref()
                        && path.last().map(String::as_str) == Some("Some")
                        && fields.len() == 1
                        && let PatKind::Tuple {
                            elems: pats,
                            rest_pos: None,
                        } = &fields[0].kind
                        && pats.len() == arity
                    {
                        return Some((pats.as_slice(), &arm.body));
                    }
                }
            }
            None
        }
        let mut match_arms: Option<(&[Pat], &Expr)> = None;
        for st in rem_stmts {
            if let StmtKind::Expr { expr, .. } = &st.kind
                && let Some(m) = find_match_in_expr(expr, fn_name, ret_elems.len())
            {
                match_arms = Some(m);
                break;
            }
        }
        if match_arms.is_none()
            && let Some(bt) = block_tail
        {
            match_arms = find_match_in_expr(bt, fn_name, ret_elems.len());
        }
        let (pat_elems, arm_body) = match_arms?;
        let mut slot_tys = Vec::with_capacity(ret_elems.len());
        let mut had_ref_wrap = false;
        for (re, pe) in ret_elems.iter().zip(pat_elems.iter()) {
            let PatKind::Ident { name: pname, .. } = &pe.kind else {
                return None;
            };
            let ht = self.scan_expr_for_var_hint(pname, arm_body)?;
            if !self.sema.types.is_unsized(ht) {
                slot_tys.push(ht);
                continue;
            }
            // Unsized deref target (e.g. `[Unalign<ResourceData>]` from `&resources`):
            // check if the returned var is bound inside `cblk` by a `Ref::from_*` call.
            let ExprKind::Path { segs: rsegs, .. } = &re.kind else {
                return None;
            };
            if rsegs.len() != 1 {
                return None;
            }
            let rvar = &rsegs[0];
            let mut wrapped: Option<TypeId> = None;
            for cs in &cblk.stmts {
                if let StmtKind::Let(__ls) = &cs.kind && let LetStmt {
                    pat: cpat,
                    init: Some(cinit),
                    ..
                } = __ls.as_ref()
                    && let PatKind::Tuple { elems: cpats, .. } = &cpat.kind
                    && cpats.first().is_some_and(
                        |p| matches!(&p.kind, PatKind::Ident { name, .. } if name.as_str() == rvar.as_str()),
                    )
                {
                    let mut cur = cinit;
                    loop {
                        match &cur.kind {
                            ExprKind::Try(inner) => cur = inner,
                            ExprKind::MethodCall(__mc) if let MethodCallExpr {
                                receiver, method, ..
                            } = __mc.as_ref() && matches!(
                                method.as_str(),
                                "ok" | "unwrap" | "expect" | "ok_or" | "ok_or_else"
                            ) =>
                            {
                                cur = receiver;
                            }
                            _ => break,
                        }
                    }
                    if let ExprKind::Call { callee, args } = &cur.kind
                        && !args.is_empty()
                        && let ExprKind::Path { segs: fsegs, .. } = &callee.kind
                        && fsegs.len() >= 2
                        && let Some(rgid) = self
                            .sema
                            .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                        && let Some(b_ty) = self.quick_infer_expr_ty(&args[0])
                        && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(b_ty), MonoArg::Type(ht)],
                            span,
                        )
                    {
                        wrapped = Some(rty);
                        had_ref_wrap = true;
                        break;
                    }
                }
            }
            slot_tys.push(wrapped?);
        }
        if !had_ref_wrap {
            return None;
        }
        let tup_ty = self.sema.types.intern_tuple(slot_tys);
        let ogid = self.sema.core_option_gid()?;
        self.sema
            .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(tup_ty)], span)
            .ok()
    }

    pub(super) fn infer_then_generic_tuple_hint(
        &mut self,
        var_name: &str,
        ie: &Expr,
        rem_stmts: &[Stmt],
        block_tail: Option<&Expr>,
    ) -> Option<TypeId> {
        // Infer `let x = cond.then(|| recv.method(...));` where `method` returns a generic
        // tuple `(A<T>, B<T>)` and a downstream `let (_, b) = x.as_ref().unwrap();` constrains
        // only a subset of the tuple's slots.
        let ExprKind::MethodCall(__mc) = &ie.kind else {
            return None;
        };
        let MethodCallExpr {
            method: then_m,
            args: then_args,
            ..
        } = __mc.as_ref();
        if then_m != "then" || then_args.len() != 1 {
            return None;
        }
        let ExprKind::Closure {
            params: cparams,
            body: cbody,
            ..
        } = &then_args[0].kind
        else {
            return None;
        };
        if !cparams.is_empty() {
            return None;
        }
        let mut call_e = cbody.as_ref();
        while let ExprKind::Block { block: b, .. } = &call_e.kind {
            if b.stmts.is_empty()
                && let Some(t) = b.tail.as_deref()
            {
                call_e = t;
            } else {
                break;
            }
        }
        let ExprKind::MethodCall(__mc) = &call_e.kind else {
            return None;
        };
        let MethodCallExpr {
            receiver: call_recv,
            method: call_m,
            ty_args: call_targs,
            ..
        } = __mc.as_ref();
        if !call_targs.is_empty() {
            return None;
        }
        let rty_raw = self.quick_infer_expr_ty(call_recv)?;
        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema.find_generic_impl_method(rty, call_m)?;
        if fdecl.generics.is_empty() {
            return None;
        }
        let ret_te = fdecl.ret.as_ref()?;
        let TypeExprKind::Tuple(ret_elems) = &ret_te.kind else {
            return None;
        };
        if ret_elems.len() < 2 {
            return None;
        }
        let ogid = self.sema.core_option_gid()?;

        fn is_var_opt_unwrap(e: &Expr, var: &str) -> bool {
            let mut cur = e;
            loop {
                match &cur.kind {
                    ExprKind::MethodCall(__mc)
                        if let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                            && matches!(
                                method.as_str(),
                                "unwrap" | "expect" | "as_ref" | "as_mut" | "clone"
                            )
                            && (args.is_empty() || method == "expect") =>
                    {
                        cur = receiver.as_ref();
                    }
                    ExprKind::Unary {
                        op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr,
                    } => {
                        cur = expr.as_ref();
                    }
                    _ => return is_var_path(cur, var),
                }
            }
        }

        fn scan_stmts_for_partial_tuple(
            this: &mut BodyChecker<'_>,
            var: &str,
            arity: usize,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            out: &mut [Option<TypeId>],
        ) {
            for (i, st) in stmts.iter().enumerate() {
                match &st.kind {
                    StmtKind::Let(__ls)
                        if let LetStmt {
                            pat,
                            init: Some(linit),
                            ..
                        } = __ls.as_ref() =>
                    {
                        if let PatKind::Tuple {
                            elems,
                            rest_pos: None,
                        } = &pat.kind
                            && elems.len() == arity
                            && is_var_opt_unwrap(linit, var)
                        {
                            let rest = &stmts[i + 1..];
                            for (j, ep) in elems.iter().enumerate() {
                                if out[j].is_none()
                                    && let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &ep.kind
                                    && let Some(bt) =
                                        this.scan_stmts_for_var_hint(bname, rest, tail, None)
                                {
                                    let inner = this.sema.types.deref_inner(bt).unwrap_or(bt);
                                    if !this.sema.types.is_unsized(inner) {
                                        out[j] = Some(inner);
                                    }
                                }
                            }
                        } else {
                            scan_expr_for_partial_tuple(this, var, arity, linit, out);
                        }
                        if ast_util::pat_binds_name(pat, var) {
                            return;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        scan_expr_for_partial_tuple(this, var, arity, expr, out);
                    }
                    _ => {}
                }
                if out.iter().any(Option::is_some) {
                    return;
                }
            }
            if let Some(t) = tail {
                scan_expr_for_partial_tuple(this, var, arity, t, out);
            }
        }

        fn scan_expr_for_partial_tuple(
            this: &mut BodyChecker<'_>,
            var: &str,
            arity: usize,
            e: &Expr,
            out: &mut [Option<TypeId>],
        ) {
            if out.iter().any(Option::is_some) {
                return;
            }
            match &e.kind {
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &block.stmts,
                        block.tail.as_deref(),
                        out,
                    );
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body: block, .. } = __wh.as_ref();
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &block.stmts,
                        block.tail.as_deref(),
                        out,
                    );
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        out,
                    );
                    if let Some(ee) = else_expr {
                        scan_expr_for_partial_tuple(this, var, arity, ee, out);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        out,
                    );
                    if let Some(ee) = else_expr {
                        scan_expr_for_partial_tuple(this, var, arity, ee, out);
                    }
                }
                ExprKind::Match { arms, .. } => {
                    for arm in arms {
                        if !ast_util::pat_binds_name(&arm.pat, var) {
                            scan_expr_for_partial_tuple(this, var, arity, &arm.body, out);
                        }
                    }
                }
                ExprKind::For(__fe)
                    if let ForExpr { pat, body, .. } = __fe.as_ref()
                        && !ast_util::pat_binds_name(pat, var) =>
                {
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &body.stmts,
                        body.tail.as_deref(),
                        out,
                    );
                }
                _ => {}
            }
        }

        let mut slots = vec![None; ret_elems.len()];
        scan_stmts_for_partial_tuple(
            self,
            var_name,
            ret_elems.len(),
            rem_stmts,
            block_tail,
            &mut slots,
        );
        if !slots.iter().any(Option::is_some) {
            return None;
        }
        let mut inf_t = BTreeMap::new();
        let mut inf_c = BTreeMap::new();
        for (rte, slot) in ret_elems.iter().zip(slots.iter()) {
            if let Some(st) = *slot {
                self.sema.unify_type_expr(
                    rte,
                    st,
                    &fdecl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    fn_mod,
                    Some(rty),
                );
            }
        }
        if inf_t.is_empty() && inf_c.is_empty() {
            return None;
        }
        let mut resolved = Vec::with_capacity(ret_elems.len());
        for rte in ret_elems {
            let rt =
                self.try_resolve_under(rte, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)?;
            resolved.push(rt);
        }
        let tup_ty = self.sema.types.intern_tuple(resolved);
        self.sema
            .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(tup_ty)], ie.span)
            .ok()
    }

    pub(super) fn infer_method_ret_from_next_call_assoc_bounds(
        &mut self,
        var_name: &str,
        recv: &Expr,
        method: &str,
        rem_stmts: &[Stmt],
        block_tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let rty = self.quick_infer_expr_ty(recv)?;
        let (gid, _) = self.sema.mono_type_origin.get(&rty).cloned()?;
        let (cur_impl_idx, mut cur_subst, cur_fdecl, _, cur_mod, _) =
            self.sema.find_generic_impl_method(rty, method)?;
        let ret_te = cur_fdecl.ret.as_ref()?;
        let TypeExprKind::Path {
            args: ref ret_args, ..
        } = ret_te.kind
        else {
            return None;
        };
        fn peel_single_block(mut e: &Expr) -> &Expr {
            loop {
                match &e.kind {
                    ExprKind::Block { block: b, .. } if b.stmts.is_empty() && b.tail.is_some() => {
                        e = b.tail.as_deref().unwrap();
                    }
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => {
                        e = inner;
                    }
                    ExprKind::Field { base, .. } => {
                        e = base;
                    }
                    _ => break,
                }
            }
            e
        }
        let find_next_method = |e: &Expr| -> Option<(String, bool)> {
            let pe = peel_single_block(e);
            match &pe.kind {
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver,
                        method: nm,
                        ..
                    } = __mc.as_ref()
                        && is_var_path(receiver, var_name) =>
                {
                    Some((nm.clone(), false))
                }
                _ => None,
            }
        };
        let mut next_m: Option<(String, bool)> = None;
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(m) = find_next_method(expr) {
                        next_m = Some(m);
                        break;
                    }
                }
                StmtKind::Let(__ls) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                    if let Some(m) = find_next_method(e) {
                        next_m = Some(m);
                        break;
                    }
                }
                _ => {}
            }
        }
        if next_m.is_none()
            && let Some(bt) = block_tail
            && let Some((nm, _)) = find_next_method(bt)
        {
            next_m = Some((nm, true));
        }
        let (next_m, is_tail_call) = next_m?;
        if let Some((_, next_imp, next_fdecl, _)) =
            self.sema.find_generic_impl_for_type_template(gid, &next_m)
            && let TypeExprKind::Path {
                args: ref next_targs,
                ..
            } = next_imp.block.target.kind
            && next_targs.len() == ret_args.len()
        {
            let mut added = false;
            // Case A: next call is the block tail with `block_expected` (e.g.
            // `let ptr = unsafe { self.transmute_unchecked(...) }; unsafe { ptr.assume_alignment::<...>() }`),
            // where `next_fdecl.ret` carries `I::Validity` from `ptr` straight into `block_expected`!
            if is_tail_call
                && let Some(bexp) = block_expected
                && let Some(ref nret_te) = next_fdecl.ret
                && let Some((exp_gid, exp_margs)) = self.sema.mono_type_origin.get(&bexp).cloned()
                && exp_gid == gid
                && let TypeExprKind::Path {
                    args: ref nret_args,
                    ..
                } = nret_te.kind
                && nret_args.len() == ret_args.len()
            {
                let mut m_idx = 0usize;
                for (nr_ga, r_ga) in nret_args.iter().zip(ret_args.iter()) {
                    let (GenericArg::Type(nr_te), GenericArg::Type(r_te)) = (nr_ga, r_ga) else {
                        continue;
                    };
                    if let Some(&MonoArg::Type(exp_arg_ty)) = exp_margs.get(m_idx) {
                        if let (TypeExprKind::Tuple(nr_tup), TypeExprKind::Tuple(r_tup)) =
                            (&nr_te.kind, &r_te.kind)
                            && let TypeKind::Tuple(exp_tup) = self.sema.types.get(exp_arg_ty).clone()
                            && nr_tup.len() == r_tup.len()
                            && nr_tup.len() == exp_tup.elems.len()
                        {
                            for ((nre, re), &expe) in
                                nr_tup.iter().zip(r_tup.iter()).zip(exp_tup.elems.iter())
                            {
                                if let TypeExprKind::Path { segs, args } = &re.kind
                                    && segs.len() == 1
                                    && args.is_empty()
                                    && cur_fdecl.generics.iter().any(|gp| {
                                        matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                    })
                                    && matches!(
                                        &nre.kind,
                                        TypeExprKind::Path { segs: ns, args: na }
                                            if ns.len() == 2 && na.is_empty()
                                    )
                                {
                                    cur_subst.types.insert(segs[0].clone(), expe);
                                    added = true;
                                }
                            }
                        } else if let TypeExprKind::Path { segs, args } = &r_te.kind
                            && segs.len() == 1
                            && args.is_empty()
                            && cur_fdecl.generics.iter().any(
                                |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }),
                            )
                        {
                            cur_subst.types.insert(segs[0].clone(), exp_arg_ty);
                            added = true;
                        }
                    }
                    m_idx += 1;
                }
            }
            // Case B: `next_imp` constrains an invariant param via `assoc_bounds` or
            // `where_assoc_bounds` (e.g. `let ptr = ptr.recall_validity(); ptr.as_ref()`
            // where `as_ref` requires `I: Invariants<Alignment = Aligned, Validity = Valid>`).
            self.sema.sync_trait_impl_index();
            for (nga, rga) in next_targs.iter().zip(ret_args.iter()) {
                let (GenericArg::Type(nte), GenericArg::Type(rte)) = (nga, rga) else {
                    continue;
                };
                let TypeExprKind::Path {
                    segs: nsegs,
                    args: npargs,
                } = &nte.kind
                else {
                    continue;
                };
                if nsegs.len() != 1 || !npargs.is_empty() {
                    continue;
                }
                let mut assoc_bounds: Vec<(Vec<String>, String, TypeExpr)> = next_imp
                    .block
                    .generics
                    .iter()
                    .find_map(|gp| match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name, assoc_bounds, ..
                            } = __tp.as_ref()
                                && name == &nsegs[0]
                                && !assoc_bounds.is_empty() =>
                        {
                            Some(assoc_bounds.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                for (lhs, tpath, aname, ate) in &next_imp.block.where_assoc_bounds {
                    if let TypeExprKind::Path { segs, args } = &lhs.kind
                        && segs.len() == 1
                        && args.is_empty()
                        && segs[0] == nsegs[0]
                    {
                        assoc_bounds.push((tpath.clone(), aname.clone(), ate.clone()));
                    }
                }
                if assoc_bounds.is_empty() {
                    continue;
                }
                let TypeExprKind::Tuple(ret_tup) = &rte.kind else {
                    continue;
                };
                for (tpath, assoc_name, bound_te) in assoc_bounds {
                    let Some(btid) = self.sema.resolve_trait_path(&tpath, next_imp.mod_id) else {
                        continue;
                    };
                    let Ok(bound_ty) = self.sema.resolve_type(&bound_te, next_imp.mod_id, None)
                    else {
                        continue;
                    };
                    let impl_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&btid)
                        .cloned()
                        .unwrap_or_default();
                    for tidx in impl_idxs {
                        let timp = &self.sema.trait_impls[tidx];
                        let TypeExprKind::Tuple(imp_tup) = &timp.block.target.kind else {
                            continue;
                        };
                        if imp_tup.len() != ret_tup.len() {
                            continue;
                        }
                        let rhs_ident = timp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::TypeAlias(__ta)
                                if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                    && *name == assoc_name =>
                            {
                                match &ty.kind {
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() =>
                                    {
                                        Some(segs[0].clone())
                                    }
                                    _ => None,
                                }
                            }
                            _ => None,
                        });
                        let Some(rhs_ident) = rhs_ident else {
                            continue;
                        };
                        let Some(slot_idx) = imp_tup.iter().position(|e| {
                            matches!(
                                &e.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && segs[0] == rhs_ident
                            )
                        }) else {
                            continue;
                        };
                        if let TypeExprKind::Path { segs, args } = &ret_tup[slot_idx].kind
                            && segs.len() == 1
                            && args.is_empty()
                            && cur_fdecl.generics.iter().any(|gp| {
                                matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                            })
                        {
                            cur_subst.types.insert(segs[0].clone(), bound_ty);
                            added = true;
                            break;
                        }
                    }
                }
            }
            if added {
                let cur_imp_gens = self.sema.generic_impls[cur_impl_idx].block.generics.clone();
                self.sema.bind_generic_trait_bound_args(
                    &cur_imp_gens,
                    cur_mod,
                    Some(rty),
                    &mut cur_subst,
                );
                self.sema.push_subst(cur_subst);
                let res = self.sema.resolve_type(ret_te, cur_mod, Some(rty)).ok();
                self.sema.pop_subst();
                if res.is_some() {
                    return res;
                }
            }
        }
        self.infer_invariants_ptr_hint(rty, &next_m, recv.span)
    }

    pub(in super::super) fn find_loop_target(
        &self,
        label: Option<&str>,
        allow_block: bool,
        span: Span,
    ) -> Result<usize, RustError> {
        if let Some(lbl) = label {
            for (i, ctx) in self.loops.iter().enumerate().rev() {
                if ctx.label.as_deref() == Some(lbl) && (allow_block || !ctx.is_block) {
                    return Ok(i);
                }
            }
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("use of undeclared label `'{lbl}`"),
            ));
        }
        for (i, ctx) in self.loops.iter().enumerate().rev() {
            if !ctx.is_block {
                return Ok(i);
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            "break/continue outside of a loop",
        ))
    }

    pub(super) fn is_diverging_expr(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Return { .. } | ExprKind::Break { .. } | ExprKind::Continue { .. } => true,
            ExprKind::Block { block, .. } => {
                if let Some(t) = block.tail.as_deref() {
                    Self::is_diverging_expr(t)
                } else {
                    block.stmts.last().is_some_and(|st| match &st.kind {
                        StmtKind::Expr { expr, .. } => Self::is_diverging_expr(expr),
                        _ => false,
                    })
                }
            }
            _ => false,
        }
    }

    pub(super) fn expr_branches_have_unbound_generic(&mut self, expr: &Expr) -> bool {
        fn is_diverging_expr(e: &Expr) -> bool {
            BodyChecker::is_diverging_expr(e)
        }
        fn collect_live_branches<'b>(e: &'b Expr, out: &mut Vec<&'b Expr>) {
            match &e.kind {
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    if let Some(t) = then_blk.tail.as_deref()
                        && !is_diverging_expr(t)
                    {
                        collect_live_branches(t, out);
                    }
                    if let Some(ee) = else_expr.as_deref()
                        && !is_diverging_expr(ee)
                    {
                        collect_live_branches(ee, out);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    if let Some(t) = then_blk.tail.as_deref()
                        && !is_diverging_expr(t)
                    {
                        collect_live_branches(t, out);
                    }
                    if let Some(ee) = else_expr.as_deref()
                        && !is_diverging_expr(ee)
                    {
                        collect_live_branches(ee, out);
                    }
                }
                ExprKind::Match { arms, .. } => {
                    for a in arms {
                        if !is_diverging_expr(&a.body) {
                            collect_live_branches(&a.body, out);
                        }
                    }
                }
                ExprKind::Block { block, .. } => {
                    if let Some(t) = block.tail.as_deref()
                        && !is_diverging_expr(t)
                    {
                        let mut found_local_init = false;
                        for st in block.stmts.iter().rev() {
                            if let StmtKind::Let(__ls) = &st.kind
                                && let LetStmt {
                                    pat,
                                    ty: None,
                                    init: Some(ie),
                                    ..
                                } = __ls.as_ref()
                            {
                                let mut bnames = Vec::new();
                                fn collect_pat_idents<'b>(p: &'b Pat, out: &mut Vec<&'b str>) {
                                    match &p.kind {
                                        PatKind::Ident { name, subpat, .. } => {
                                            out.push(name.as_str());
                                            if let Some(sp) = subpat {
                                                collect_pat_idents(sp, out);
                                            }
                                        }
                                        PatKind::Tuple { elems, .. } => {
                                            for e in elems {
                                                collect_pat_idents(e, out);
                                            }
                                        }
                                        PatKind::TupleStruct(__ts) => {
                                            let TupleStructPat { elems, .. } = __ts.as_ref();
                                            for e in elems {
                                                collect_pat_idents(e, out);
                                            }
                                        }
                                        PatKind::Ref { inner, .. } => {
                                            collect_pat_idents(inner, out);
                                        }
                                        _ => {}
                                    }
                                }
                                collect_pat_idents(pat, &mut bnames);
                                if bnames.iter().any(|bn| ast_util::expr_mentions_ident(t, bn)) {
                                    out.push(ie);
                                    found_local_init = true;
                                    break;
                                }
                            }
                        }
                        if !found_local_init {
                            collect_live_branches(t, out);
                        }
                    }
                }
                _ => {
                    if !is_diverging_expr(e) {
                        out.push(e);
                    }
                }
            }
        }
        let mut leaves = Vec::new();
        collect_live_branches(expr, &mut leaves);
        if leaves.is_empty() {
            return false;
        }
        let is_concrete_ctor = |this: &mut Self, leaf: &Expr, vname: &str| {
            if let ExprKind::Call { callee, args } = &leaf.kind
                && args.len() == 1
                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && segs.last().map(String::as_str) == Some(vname)
            {
                !expr_needs_inference_hint(&args[0]) && !this.expr_has_unbound_generic_ret(&args[0])
            } else {
                false
            }
        };
        if leaves.iter().any(|l| is_concrete_ctor(self, l, "Some")) {
            return false;
        }
        if leaves.iter().any(|l| is_concrete_ctor(self, l, "Ok"))
            && leaves.iter().any(|l| is_concrete_ctor(self, l, "Err"))
        {
            return false;
        }
        leaves.iter().all(|leaf| match &leaf.kind {
            ExprKind::Tuple(es) => es
                .iter()
                .any(|e| expr_needs_inference_hint(e) || self.expr_has_unbound_generic_ret(e)),
            _ => expr_needs_inference_hint(leaf) || self.expr_has_unbound_generic_ret(leaf),
        })
    }

    pub(super) fn expr_is_concrete_non_generic(&mut self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Path { segs, args: __pa }
                if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
            {
                self.sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                    .is_none()
                    && self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .is_some()
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                {
                    if self
                        .sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .is_some()
                    {
                        return true;
                    }
                    if self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        .is_none()
                        && self
                            .sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .is_some()
                    {
                        return true;
                    }
                }
                false
            }
            ExprKind::Block { block, .. } => block
                .tail
                .as_deref()
                .is_some_and(|t| self.expr_is_concrete_non_generic(t)),
            ExprKind::Try(inner) => self.expr_is_concrete_non_generic(inner),
            ExprKind::Match { scrutinee, arms } => {
                let live: Vec<&Expr> = arms
                    .iter()
                    .map(|a| &a.body)
                    .filter(|b| !Self::is_diverging_expr(b))
                    .collect();
                if live.is_empty() {
                    return false;
                }
                let scrut_concrete = !expr_needs_inference_hint(scrutinee)
                    && !self.expr_has_unbound_generic_ret(scrutinee);
                let is_concrete_arm = |this: &mut Self, b: &Expr| -> bool {
                    this.expr_is_concrete_non_generic(b)
                        || (scrut_concrete
                            && !expr_needs_inference_hint(b)
                            && !this.expr_has_unbound_generic_ret(b))
                };
                if live.iter().all(|b| is_concrete_arm(self, b)) {
                    return true;
                }
                fn unwrap_single_block(b: &Expr) -> &Expr {
                    match &b.kind {
                        ExprKind::Block { block, .. }
                            if block.stmts.is_empty() && block.tail.is_some() =>
                        {
                            block.tail.as_deref().unwrap()
                        }
                        _ => b,
                    }
                }
                fn is_ctor<'b>(b: &'b Expr, vname: &str) -> Option<&'b Expr> {
                    let b = unwrap_single_block(b);
                    if let ExprKind::Call { callee, args } = &b.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, args: __pa } = &callee.kind
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs.last().map(String::as_str) == Some(vname)
                    {
                        Some(&args[0])
                    } else {
                        None
                    }
                }
                if live
                    .iter()
                    .all(|b| is_ctor(b, "Ok").is_some() || is_ctor(b, "Err").is_some())
                    && live
                        .iter()
                        .any(|b| is_ctor(b, "Ok").is_some_and(|a| is_concrete_arm(self, a)))
                    && live
                        .iter()
                        .any(|b| is_ctor(b, "Err").is_some_and(|a| is_concrete_arm(self, a)))
                {
                    return true;
                }
                if live.iter().all(|b| {
                    is_ctor(b, "Some").is_some()
                        || ast_util::is_bare_none_path(unwrap_single_block(b))
                }) && live
                    .iter()
                    .any(|b| is_ctor(b, "Some").is_some_and(|a| is_concrete_arm(self, a)))
                {
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    pub(super) fn infer_vec_item_result_ok_hint(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        fn find_result_ok_te(te: &TypeExpr) -> Option<&TypeExpr> {
            match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.last().map(String::as_str) == Some("Result")
                        && args.len() == 2
                        && let GenericArg::Type(ok_te) = &args[0]
                        && !type_expr_has_infer(ok_te)
                    {
                        return Some(ok_te);
                    }
                    args.iter().find_map(|ga| match ga {
                        GenericArg::Type(t) => find_result_ok_te(t),
                        _ => None,
                    })
                }
                TypeExprKind::Tuple(es) => es.iter().find_map(find_result_ok_te),
                _ => None,
            }
        }
        fn scan_expr(this: &mut BodyChecker<'_>, var: &str, e: &Expr) -> Option<TypeId> {
            match &e.kind {
                ExprKind::Try(inner) => scan_expr(this, var, inner),
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let (tpl_mod, tpl_gens, typed_params) = {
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
                            (tpl.mod_id, tpl.decl.generics.clone(), ps)
                        };
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !is_var_path(a, var) {
                                continue;
                            }
                            if let TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } = &pte.kind
                                && psegs.len() == 1
                                && pargs.is_empty()
                                && let Some(GenericParam::Type(__tp)) =
                                    tpl_gens.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name: gn, .. } = __tp1.as_ref(); gn == &psegs[0] })
                                    }) && let TypeGenericParam { assoc_bounds, .. } = __tp.as_ref()
                            {
                                for (tpath, aname, ate) in assoc_bounds {
                                    if tpath.last().map(String::as_str) == Some("IntoIterator")
                                        && aname == "Item"
                                        && let Some(ok_te) = find_result_ok_te(ate)
                                        && let Ok(ok_ty) =
                                            this.sema.resolve_type(ok_te, tpl_mod, None)
                                    {
                                        return Some(ok_ty);
                                    }
                                }
                            }
                        }
                    }
                    args.iter().find_map(|a| scan_expr(this, var, a))
                }
                ExprKind::Block { block, .. } => {
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                    .or_else(|| else_expr.as_deref().and_then(|ee| scan_expr(this, var, ee))),
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                        .or_else(|| else_expr.as_deref().and_then(|ee| scan_expr(this, var, ee)))
                }
                ExprKind::Match { arms, .. } => {
                    arms.iter().find_map(|a| scan_expr(this, var, &a.body))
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
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(this, var, expr) {
                            return Some(t);
                        }
                    }
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, init, .. } = __ls.as_ref();
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(this, var, ie)
                        {
                            return Some(t);
                        }
                        if matches!(&pat.kind, PatKind::Ident { name, .. } if name == var) {
                            return None;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| scan_expr(this, var, t))
        }
        scan_stmts(self, var, stmts, tail)
    }

    pub(super) fn is_core_vec_empty_init(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "Vec"
                    && matches!(
                        segs.last().map(String::as_str),
                        Some("new" | "with_capacity")
                    )
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    Some(self.unwrap_generic_type_alias(raw_gid)) == self.sema.core_vec_gid()
                } else {
                    false
                }
            }
            ExprKind::Block { block, .. } => {
                block.stmts.len() == 1
                    && matches!(
                        &block.stmts[0].kind,
                        StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                            init: Some(inner),
                            ty: None,
                            else_blk: None,
                            ..
                        } if self.is_core_vec_empty_init(inner)))
                    && block.tail.as_deref().is_some_and(|t| {
                        is_var_path(t, "__v")
                            || is_var_path(t, "__vec_lit")
                            || is_var_path(t, "__vec_buf")
                    })
            }
            _ => false,
        }
    }

    pub(super) fn untyped_deferred_container_gid(
        &mut self,
        e: &Expr,
    ) -> Option<(GenericTypeId, bool)> {
        if self.is_core_vec_empty_init(e) {
            return self.sema.core_vec_gid().map(|g| (g, false));
        }
        if ast_util::is_bare_none_path(e) {
            return self.sema.core_option_gid().map(|g| (g, false));
        }
        if let ExprKind::Call { callee, args } = &e.kind
            && args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &callee.kind
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && self.sema.generic_types[raw_gid.0 as usize].generics.len() == 1
            && let eff = self.unwrap_generic_type_alias(raw_gid)
            && let Some((_, push_imp, push_fd, _)) =
                self.sema.find_generic_impl_for_type_template(eff, "push")
            && push_fd.params.len() == 2
            && matches!(push_fd.params.first(), Some(FnParam::SelfParam { .. }))
            && {
                let fut_tid = self.sema.core_trait_id("future", "Future");
                let has_fut_or_stream = |sema: &Sema,
                                         gens: &[GenericParam],
                                         wheres: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
                                         m: usize| {
                    gens.iter().any(|gp| {
                        matches!(gp, GenericParam::Type(tp) if tp.trait_bounds.iter().any(|bp| {
                            sema.resolve_trait_path(bp, m) == fut_tid
                                || bp.last().map(String::as_str) == Some("Stream")
                        }))
                    }) || wheres.iter().any(|(_, bp, _)| {
                        sema.resolve_trait_path(bp, m) == fut_tid
                            || bp.last().map(String::as_str) == Some("Stream")
                    })
                };
                self.sema.sync_trait_impl_index();
                has_fut_or_stream(
                    self.sema,
                    &push_imp.block.generics,
                    &push_imp.block.where_trait_bounds,
                    push_imp.mod_id,
                ) || self
                    .sema
                    .find_generic_impl_for_type_template(eff, "new")
                    .is_some_and(|(_, imp, _, _)| {
                        has_fut_or_stream(
                            self.sema,
                            &imp.block.generics,
                            &imp.block.where_trait_bounds,
                            imp.mod_id,
                        )
                    })
                    || {
                        let gt = &self.sema.generic_types[eff.0 as usize];
                        has_fut_or_stream(self.sema, &gt.generics, &[], gt.mod_id)
                    }
                    || ["poll_next", "poll"].into_iter().any(|pm| {
                        self.sema
                            .trait_impl_by_generic_target
                            .get(&super::super::super::GidNameRef(eff, pm))
                            .is_some_and(|idxs| {
                                idxs.iter().any(|&idx| {
                                    let timpl = &self.sema.trait_impls[idx];
                                    has_fut_or_stream(
                                        self.sema,
                                        &timpl.block.generics,
                                        &timpl.block.where_trait_bounds,
                                        timpl.mod_id,
                                    )
                                })
                            })
                    })
            }
        {
            return Some((raw_gid, true));
        }
        None
    }
}

pub(super) fn stmts_have_mut_ref_on(name: &str, stmts: &[Stmt], tail: Option<&Expr>) -> bool {
    fn expr_has_mut_ref(name: &str, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOfMut,
                expr,
            } => is_var_path(expr, name) || expr_has_mut_ref(name, expr),
            ExprKind::Unary { expr, .. }
            | ExprKind::Try(expr)
            | ExprKind::Cast { expr, .. }
            | ExprKind::Field { base: expr, .. } => expr_has_mut_ref(name, expr),
            ExprKind::Call { callee, args } => {
                expr_has_mut_ref(name, callee) || args.iter().any(|a| expr_has_mut_ref(name, a))
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                expr_has_mut_ref(name, receiver) || args.iter().any(|a| expr_has_mut_ref(name, a))
            }
            ExprKind::Closure { body, .. } => expr_has_mut_ref(name, body),
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                stmts_have_mut_ref_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::While(__wh) => {
                let WhileExpr { body: block, .. } = __wh.as_ref();
                stmts_have_mut_ref_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr { body: block, .. } = __wl.as_ref();
                stmts_have_mut_ref_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::For(__fe) => {
                let ForExpr { body: block, .. } = __fe.as_ref();
                stmts_have_mut_ref_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                expr_has_mut_ref(name, cond)
                    || stmts_have_mut_ref_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_mut_ref(name, ee))
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                expr_has_mut_ref(name, scrutinee)
                    || stmts_have_mut_ref_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_mut_ref(name, ee))
            }
            ExprKind::Match { scrutinee, arms } => {
                expr_has_mut_ref(name, scrutinee)
                    || arms.iter().any(|a| expr_has_mut_ref(name, &a.body))
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                es.iter().any(|x| expr_has_mut_ref(name, x))
            }
            _ => false,
        }
    }
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Expr { expr, .. } => expr_has_mut_ref(name, expr),
        StmtKind::Let(__ls) => {
            let LetStmt { init, else_blk, .. } = __ls.as_ref();
            init.as_ref().is_some_and(|e| expr_has_mut_ref(name, e))
                || else_blk
                    .as_ref()
                    .is_some_and(|b| stmts_have_mut_ref_on(name, &b.stmts, b.tail.as_deref()))
        }
        StmtKind::Item(_) => false,
    }) || tail.is_some_and(|t| expr_has_mut_ref(name, t))
}

pub(super) fn stmts_have_push_on(name: &str, stmts: &[Stmt], tail: Option<&Expr>) -> bool {
    fn expr_has_push_on(name: &str, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref();
                if matches!(method.as_str(), "push" | "push_back" | "push_front")
                    && ty_args.is_empty()
                    && args.len() == 1
                    && is_var_path(receiver, name)
                {
                    return true;
                }
                expr_has_push_on(name, receiver) || args.iter().any(|a| expr_has_push_on(name, a))
            }
            ExprKind::Block { block, .. } => {
                stmts_have_push_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                expr_has_push_on(name, cond)
                    || stmts_have_push_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_push_on(name, ee))
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                expr_has_push_on(name, scrutinee)
                    || stmts_have_push_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_push_on(name, ee))
            }
            ExprKind::Match { scrutinee, arms } => {
                expr_has_push_on(name, scrutinee)
                    || arms.iter().any(|a| expr_has_push_on(name, &a.body))
            }
            ExprKind::Loop { body, .. } => {
                stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                expr_has_push_on(name, cond)
                    || stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    scrutinee, body, ..
                } = __wl.as_ref();
                expr_has_push_on(name, scrutinee)
                    || stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::For(__fe) => {
                let ForExpr { iter, body, .. } = __fe.as_ref();
                expr_has_push_on(name, iter)
                    || stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::Call { callee, args } => {
                expr_has_push_on(name, callee) || args.iter().any(|a| expr_has_push_on(name, a))
            }
            ExprKind::Closure { body, .. } => expr_has_push_on(name, body),
            ExprKind::Async(__ae) => {
                let AsyncExpr { body, .. } = __ae.as_ref();
                stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::Array(es) | ExprKind::Tuple(es) => {
                es.iter().any(|e| expr_has_push_on(name, e))
            }
            ExprKind::Unary { expr, .. }
            | ExprKind::Try(expr)
            | ExprKind::Cast { expr, .. }
            | ExprKind::Field { base: expr, .. } => expr_has_push_on(name, expr),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                expr_has_push_on(name, lhs) || expr_has_push_on(name, rhs)
            }
            ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                expr_has_push_on(name, v)
            }
            _ => false,
        }
    }
    for st in stmts {
        match &st.kind {
            StmtKind::Let(__ls) => {
                let LetStmt {
                    pat,
                    init,
                    else_blk,
                    ..
                } = __ls.as_ref();
                if init.as_ref().is_some_and(|e| expr_has_push_on(name, e))
                    || else_blk
                        .as_ref()
                        .is_some_and(|b| stmts_have_push_on(name, &b.stmts, b.tail.as_deref()))
                {
                    return true;
                }
                if matches!(&pat.kind, PatKind::Ident { name: pn, .. } if pn == name) {
                    return false;
                }
            }
            StmtKind::Expr { expr, .. } => {
                if expr_has_push_on(name, expr) {
                    return true;
                }
            }
            StmtKind::Item(_) => {}
        }
    }
    tail.is_some_and(|t| expr_has_push_on(name, t))
}

pub(super) fn stmts_have_assign_on(name: &str, stmts: &[Stmt], tail: Option<&Expr>) -> bool {
    fn expr_has_assign_on(name: &str, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Assign { lhs, rhs } => {
                is_var_path(lhs, name) || expr_has_assign_on(name, rhs)
            }
            ExprKind::Block { block, .. } => {
                stmts_have_assign_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                expr_has_assign_on(name, cond)
                    || stmts_have_assign_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_assign_on(name, ee))
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    scrutinee,
                    then_blk,
                    else_expr,
                    ..
                } = __il.as_ref();
                expr_has_assign_on(name, scrutinee)
                    || stmts_have_assign_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_assign_on(name, ee))
            }
            ExprKind::Match { scrutinee, arms } => {
                expr_has_assign_on(name, scrutinee)
                    || arms.iter().any(|a| expr_has_assign_on(name, &a.body))
            }
            ExprKind::Loop { body, .. } => {
                stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                expr_has_assign_on(name, cond)
                    || stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    scrutinee, body, ..
                } = __wl.as_ref();
                expr_has_assign_on(name, scrutinee)
                    || stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::For(__fe) => {
                let ForExpr { iter, body, .. } = __fe.as_ref();
                expr_has_assign_on(name, iter)
                    || stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            _ => false,
        }
    }
    for st in stmts {
        match &st.kind {
            StmtKind::Let(__ls) => {
                let LetStmt {
                    pat,
                    init,
                    else_blk,
                    ..
                } = __ls.as_ref();
                if init.as_ref().is_some_and(|e| expr_has_assign_on(name, e))
                    || else_blk
                        .as_ref()
                        .is_some_and(|b| stmts_have_assign_on(name, &b.stmts, b.tail.as_deref()))
                {
                    return true;
                }
                if matches!(&pat.kind, PatKind::Ident { name: pn, .. } if pn == name) {
                    return false;
                }
            }
            StmtKind::Expr { expr, .. } => {
                if expr_has_assign_on(name, expr) {
                    return true;
                }
            }
            StmtKind::Item(_) => {}
        }
    }
    tail.is_some_and(|t| expr_has_assign_on(name, t))
}

pub(crate) fn patch_provisional_either_block(
    blk: &mut HirBlock,
    ty: TypeId,
    vidx: usize,
    disc: i128,
) {
    for st in &mut blk.stmts {
        match st {
            HirStmt::Let { init: Some(e), .. } => patch_provisional_either_expr(e, ty, vidx, disc),
            HirStmt::Expr { expr: e, .. } => patch_provisional_either_expr(e, ty, vidx, disc),
            _ => {}
        }
    }
    if let Some(t) = blk.tail.as_deref_mut() {
        patch_provisional_either_expr(t, ty, vidx, disc);
    }
}

pub(crate) fn patch_provisional_either_expr(e: &mut HirExpr, ty: TypeId, vidx: usize, disc: i128) {
    match &mut e.kind {
        HirExprKind::Return { value: Some(rv) } => {
            if rv.ty == TY_UNIT
                && let HirExprKind::EnumInit(ei) = &mut rv.kind
                && ei.variant_idx == vidx
            {
                ei.discriminant = disc;
                rv.ty = ty;
            } else {
                patch_provisional_either_expr(rv, ty, vidx, disc);
            }
        }
        HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
            patch_provisional_either_block(block, ty, vidx, disc);
        }
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            patch_provisional_either_expr(cond, ty, vidx, disc);
            patch_provisional_either_block(then_blk, ty, vidx, disc);
            if let Some(ee) = else_expr.as_deref_mut() {
                patch_provisional_either_expr(ee, ty, vidx, disc);
            }
        }
        HirExprKind::Match(m) => {
            patch_provisional_either_expr(&mut m.scrutinee, ty, vidx, disc);
            for a in &mut m.arms {
                if let Some(g) = &mut a.guard {
                    patch_provisional_either_expr(g, ty, vidx, disc);
                }
                patch_provisional_either_expr(&mut a.body, ty, vidx, disc);
            }
        }
        HirExprKind::Break { value: Some(v), .. }
        | HirExprKind::Unary { expr: v, .. }
        | HirExprKind::Cast { expr: v } => patch_provisional_either_expr(v, ty, vidx, disc),
        HirExprKind::Binary { lhs, rhs, .. }
        | HirExprKind::Assign { lhs, rhs }
        | HirExprKind::CompoundAssign { lhs, rhs, .. } => {
            patch_provisional_either_expr(lhs, ty, vidx, disc);
            patch_provisional_either_expr(rhs, ty, vidx, disc);
        }
        _ => {}
    }
}
