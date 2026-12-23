//! Statement-list forward variable-hint scanning and pattern hint-environment bindings.

use super::*;
use crate::rust::sema::body::ast_util::stmt_mentions_ident;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn scan_stmts_for_var_hint(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        if self.ctor_hint_depth >= 8 {
            return None;
        }
        let mut shadowed = false;
        let mut shadow_limit = stmts.len();
        let mut last_mention_idx: Option<usize> = None;
        let mut scan_tracked: hashbrown::HashSet<&str> = hashbrown::HashSet::new();
        scan_tracked.insert(name);
        let mut st_idents: hashbrown::HashSet<&str> = hashbrown::HashSet::new();
        for (i, st) in stmts.iter().enumerate() {
            let hit = if scan_tracked.len() <= 4 {
                scan_tracked.iter().any(|&id| stmt_mentions_ident(st, id))
            } else {
                st_idents.clear();
                collect_stmt_idents(st, &mut st_idents);
                st_idents.iter().any(|id| scan_tracked.contains(*id))
            };
            if hit {
                last_mention_idx = Some(i);
                if let StmtKind::Let(__ls) = &st.kind
                    && let LetStmt { pat, .. } = __ls.as_ref()
                    && !pat_binds_name(pat, name)
                {
                    collect_pat_bound_idents(pat, &mut scan_tracked);
                }
            }
            if matches!(&st.kind, StmtKind::Let(__ls) if { let LetStmt { pat, .. } = __ls.as_ref(); pat_binds_name(pat, name) })
            {
                shadowed = true;
                shadow_limit = i + 1;
                break;
            }
        }
        let tail_mentions = !shadowed
            && tail.is_some_and(|te| {
                if scan_tracked.len() <= 4 {
                    scan_tracked.iter().any(|&id| expr_mentions_ident(te, id))
                } else {
                    st_idents.clear();
                    collect_expr_idents(te, &mut st_idents);
                    st_idents.iter().any(|id| scan_tracked.contains(*id))
                }
            });
        if last_mention_idx.is_none() && !tail_mentions {
            return None;
        }
        let scan_end = if tail_mentions {
            shadow_limit
        } else {
            last_mention_idx.unwrap() + 1
        };
        let env_mark = self.hint_env.len();
        self.hint_env.push((String::from(name), None));
        let tail_is_bare_into = tail.is_some_and(|te| {
            matches!(
                &te.kind,
                ExprKind::MethodCall(__mc)
                    if { let MethodCallExpr { receiver, method, ty_args, args } = __mc.as_ref(); method == "into"
                        && ty_args.is_empty()
                        && args.is_empty()
                        && is_var_path(receiver, name) })
        });
        if tail_mentions
            && !tail_is_bare_into
            && (self.hint_target_gid.is_some()
                || !stmts[..scan_end]
                    .iter()
                    .any(|st| matches!(st.kind, StmtKind::Let(_))))
            && let Some(te) = tail
            && let Some(exp) = block_expected
            && exp != TY_UNIT
            && let Some(t) = self.unwrap_var_use(te, name, exp)
        {
            self.hint_env.truncate(env_mark);
            return Some(t);
        }
        if tail_mentions
            && block_expected.is_none()
            && self.is_inferring_ret
            && self.scopes.len() <= 2
            && let Some(item_ty) = self.rpit_iter_item
            && let Some(te) = tail
        {
            if let ExprKind::Call { callee, args } = &te.kind
                && args.len() == 1
                && let ExprKind::Path { segs, .. } = &callee.kind
                && matches!(segs.last().map(String::as_str), Some("Some" | "once"))
                && let Some(t) = self.unwrap_var_use(&args[0], name, item_ty)
            {
                self.hint_env.truncate(env_mark);
                return Some(t);
            }
            if let ExprKind::MethodCall(__mc) = &te.kind
                && let MethodCallExpr { method, args, .. } = __mc.as_ref()
                && method == "chain"
                && args.len() == 1
                && is_var_path(&args[0], name)
                && let Some(ogid) = self.sema.core_option_gid()
                && self.hint_target_gid == Some(ogid)
                && !self.sema.types.is_unsized(item_ty)
                && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(item_ty)],
                    te.span,
                )
            {
                self.hint_env.truncate(env_mark);
                return Some(opt_ty);
            }
        }
        let mut binds_needed = vec![false; scan_end];
        if scan_end > 1 || tail_mentions {
            let mut stmt_idents: Vec<hashbrown::HashSet<&str>> = Vec::with_capacity(scan_end);
            let mut tracked: hashbrown::HashSet<&str> = hashbrown::HashSet::new();
            tracked.insert(name);
            let mut mentions_tracked = vec![false; scan_end];
            for (i, st) in stmts[..scan_end].iter().enumerate() {
                let mut idents = hashbrown::HashSet::new();
                collect_stmt_idents(st, &mut idents);
                if idents.iter().any(|id| tracked.contains(*id)) {
                    mentions_tracked[i] = true;
                    if let StmtKind::Let(__ls) = &st.kind
                        && let LetStmt { pat, .. } = __ls.as_ref()
                    {
                        collect_pat_bound_idents(pat, &mut tracked);
                    }
                }
                stmt_idents.push(idents);
            }
            let mut needed: hashbrown::HashSet<&str> = hashbrown::HashSet::new();
            if let Some(te) = tail {
                let mut tail_idents = hashbrown::HashSet::new();
                collect_expr_idents(te, &mut tail_idents);
                if tail_mentions || tail_idents.iter().any(|id| tracked.contains(*id)) {
                    for id in tail_idents {
                        needed.insert(id);
                    }
                }
            }
            for i in (0..scan_end).rev() {
                if let StmtKind::Let(__ls) = &stmts[i].kind
                    && let LetStmt { pat, .. } = __ls.as_ref()
                    && !pat_binds_name(pat, name)
                    && pat_binds_any_in(pat, &needed)
                {
                    binds_needed[i] = true;
                    for &id in &stmt_idents[i] {
                        needed.insert(id);
                    }
                }
                if mentions_tracked[i] {
                    for &id in &stmt_idents[i] {
                        needed.insert(id);
                    }
                }
            }
        }
        let mut found = None;
        let mut unsized_fallback: Option<TypeId> = None;
        let mut push_untyped_fallback: Option<TypeId> = None;
        for (idx_s, st) in stmts[..scan_end].iter().enumerate() {
            let rem_s = &stmts[idx_s + 1..];
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt {
                        pat,
                        ty,
                        init,
                        else_blk,
                    } = __ls.as_ref();
                    let init_mentions = init
                        .as_ref()
                        .is_some_and(|ie| expr_mentions_ident(ie, name));
                    let binds_later = binds_needed[idx_s];
                    let ann = if init_mentions || binds_later {
                        ty.as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                    } else {
                        None
                    };
                    let mut scanned_ident_for_eff_ann = false;
                    if init_mentions && let Some(ie) = init {
                        let mut as_chunks_hint: Option<TypeId> = None;
                        let eff_ann = ann.or_else(|| {
                            if let PatKind::Ident {
                                name: tname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            {
                                if let (Some(te), Some(exp)) = (tail, block_expected)
                                    && !rem_s.iter().any(|s| {
                                        matches!(&s.kind, StmtKind::Let(__ls) if { let LetStmt { pat, .. } = __ls.as_ref(); pat_binds_name(pat, tname) })
                                    })
                                    && let Some(t) = self.unwrap_var_use(te, tname, exp)
                                {
                                    return Some(t);
                                }
                                if self.ctor_hint_depth < 4 {
                                    scanned_ident_for_eff_ann = true;
                                    self.ctor_hint_depth += 1;
                                    let next_tgid = ty
                                        .as_ref()
                                        .and_then(|te| match &te.kind {
                                            TypeExprKind::Path { segs, .. } => self
                                                .sema
                                                .resolve_generic_type_path(segs, self.mod_id)
                                                .map(|g| self.unwrap_generic_type_alias(g)),
                                            _ => None,
                                        })
                                        .or_else(|| self.extract_unannotated_ctor_gid(ie))
                                        .or_else(|| match &ie.kind {
                                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                    && __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                                    && segs.last().map(String::as_str)
                                                        == Some("Some")
                                                {
                                                    self.sema.core_option_gid()
                                                } else {
                                                    None
                                                }
                                            }
                                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && segs.last().map(String::as_str)
                                                    == Some("None") =>
                                            {
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::MethodCall(_)
                                                if self.hint_target_gid.is_some() =>
                                            {
                                                let mut chain: Vec<&str> = Vec::new();
                                                let mut cur_e = ie;
                                                while let ExprKind::MethodCall(__mc) = &cur_e.kind && let MethodCallExpr {
                                                    receiver,
                                                    method,
                                                    ..
                                                } = __mc.as_ref()
                                                {
                                                    chain.push(method.as_str());
                                                    cur_e = receiver.as_ref();
                                                }
                                                if is_var_path(cur_e, name) {
                                                    let mut cur_gid = self.unwrap_generic_type_alias(
                                                        self.hint_target_gid.unwrap(),
                                                    );
                                                    let mut ok_chain = true;
                                                    for &m in chain.iter().rev() {
                                                        let next_g = if let Some((_, imp, fdecl, _)) =
                                                            self.sema
                                                                .find_generic_impl_for_type_template(
                                                                    cur_gid, m,
                                                                )
                                                            && let Some(TypeExpr {
                                                                kind:
                                                                    TypeExprKind::Path {
                                                                        segs: rsegs,
                                                                        ..
                                                                    },
                                                                ..
                                                            }) = &fdecl.ret
                                                        {
                                                            if rsegs.as_slice() == ["Self"] {
                                                                Some(cur_gid)
                                                            } else {
                                                                self.sema
                                                                    .resolve_generic_type_path(
                                                                        rsegs, imp.mod_id,
                                                                    )
                                                                    .map(|g| {
                                                                        self.unwrap_generic_type_alias(
                                                                            g,
                                                                        )
                                                                    })
                                                            }
                                                        } else {
                                                            self.sema.sync_trait_impl_index();
                                                            let cands = self
                                                                .sema
                                                                .trait_impl_by_generic_target
                                                                .get(&(cur_gid, String::from(m)))
                                                                .cloned()
                                                                .unwrap_or_default();
                                                            cands.into_iter().find_map(|ti_idx| {
                                                                let imp_mod = self.sema.trait_impls
                                                                    [ti_idx]
                                                                    .mod_id;
                                                                let rsegs = self.sema.trait_impls
                                                                    [ti_idx]
                                                                    .block
                                                                    .items
                                                                    .iter()
                                                                    .find_map(|it| match &it.kind {
                                                                        ItemKind::Fn(f)
                                                                            if f.name == m =>
                                                                        {
                                                                            match f
                                                                                .ret
                                                                                .as_ref()
                                                                                .map(|r| &r.kind)
                                                                            {
                                                                                Some(
                                                                                    TypeExprKind::Path {
                                                                                        segs,
                                                                                        ..
                                                                                    },
                                                                                ) => Some(
                                                                                    segs.clone(),
                                                                                ),
                                                                                _ => None,
                                                                            }
                                                                        }
                                                                        _ => None,
                                                                    })?;
                                                                if rsegs.as_slice() == ["Self"] {
                                                                    Some(cur_gid)
                                                                } else {
                                                                    self.sema
                                                                        .resolve_generic_type_path(
                                                                            &rsegs, imp_mod,
                                                                        )
                                                                        .map(|g| {
                                                                            self.unwrap_generic_type_alias(
                                                                                g,
                                                                            )
                                                                        })
                                                                }
                                                            })
                                                        };
                                                        if let Some(ng) = next_g {
                                                            cur_gid = ng;
                                                        } else {
                                                            ok_chain = false;
                                                            break;
                                                        }
                                                    }
                                                    ok_chain.then_some(cur_gid)
                                                } else {
                                                    None
                                                }
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            is_var_path(ie, name)
                                                .then_some(self.hint_target_gid)
                                                .flatten()
                                        });
                                    let saved_tgid =
                                        core::mem::replace(&mut self.hint_target_gid, next_tgid);
                                    let h = self.scan_stmts_for_var_hint(
                                        tname,
                                        rem_s,
                                        tail,
                                        block_expected,
                                    );
                                    self.hint_target_gid = saved_tgid;
                                    self.ctor_hint_depth -= 1;
                                    return h;
                                }
                            } else if let PatKind::Tuple { elems, .. } = &pat.kind
                                && !elems.is_empty()
                                && self.ctor_hint_depth < 4
                            {
                                let is_as_chunks = elems.len() == 2
                                    && matches!(
                                        &ie.kind,
                                        ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                        } = __mc.as_ref(); ty_args.is_empty()
                                            && args.is_empty()
                                            && is_var_path(receiver, name)
                                            && matches!(
                                                method.as_str(),
                                                "as_chunks"
                                                    | "as_chunks_mut"
                                                    | "as_rchunks"
                                                    | "as_rchunks_mut"
                                            ) });
                                if is_as_chunks
                                    && let ExprKind::MethodCall(__mc) = &ie.kind && let MethodCallExpr { method, .. } = __mc.as_ref()
                                {
                                    let is_rchunk = method.contains("rchunks");
                                    let is_mut_c = method.ends_with("_mut");
                                    let chunk_slot = if is_rchunk { 1 } else { 0 };
                                    if let PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    } = &elems[chunk_slot].kind
                                    {
                                        self.ctor_hint_depth += 1;
                                        let saved_tgid = self.hint_target_gid.take();
                                        let chunk_ty_opt = self.scan_stmts_for_var_hint(
                                            ename,
                                            rem_s,
                                            tail,
                                            block_expected,
                                        );
                                        self.hint_target_gid = saved_tgid;
                                        self.ctor_hint_depth -= 1;
                                        if let Some(chunk_ty) = chunk_ty_opt {
                                            let inner_sl = self
                                                .sema
                                                .types
                                                .deref_inner(chunk_ty)
                                                .unwrap_or(chunk_ty);
                                            if let TypeKind::Slice(arr_ty) =
                                                *self.sema.types.get(inner_sl)
                                                && let TypeKind::Array {
                                                    elem: base_elem, ..
                                                } = *self.sema.types.get(arr_ty)
                                            {
                                                let base_sl =
                                                    self.sema.types.intern_slice(base_elem);
                                                let base_ref =
                                                    self.sema.types.intern_ref(is_mut_c, base_sl);
                                                as_chunks_hint = Some(base_ref);
                                                return None;
                                            }
                                        }
                                    }
                                }
                                let is_split_at = matches!(
                                    &ie.kind,
                                    ExprKind::MethodCall(__mc)
                                        if { let MethodCallExpr { receiver, method, .. } = __mc.as_ref(); matches!(
                                            method.as_str(),
                                            "split_at"
                                                | "split_at_mut"
                                                | "split_at_unchecked"
                                                | "split_at_mut_unchecked"
                                        ) && is_var_path(receiver, name) });
                                self.ctor_hint_depth += 1;
                                let saved_tgid = self.hint_target_gid.take();
                                let mut etys = Vec::with_capacity(elems.len());
                                let mut ok = true;
                                let mut split_hint: Option<TypeId> = None;
                                for el in elems {
                                    if let PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    } = &el.kind
                                        && let Some(et) = self.scan_stmts_for_var_hint(
                                            ename,
                                            rem_s,
                                            tail,
                                            block_expected,
                                        )
                                    {
                                        if is_split_at && split_hint.is_none() {
                                            let inner =
                                                self.sema.types.deref_inner(et).unwrap_or(et);
                                            if matches!(
                                                self.sema.types.get(inner),
                                                TypeKind::Slice(_)
                                            ) {
                                                split_hint = Some(inner);
                                            }
                                        }
                                        etys.push(et);
                                    } else {
                                        ok = false;
                                        if !is_split_at {
                                            break;
                                        }
                                    }
                                }
                                self.hint_target_gid = saved_tgid;
                                self.ctor_hint_depth -= 1;
                                if let Some(sh) = split_hint {
                                    if unsized_fallback.is_none() {
                                        unsized_fallback = Some(sh);
                                    }
                                    return None;
                                }
                                if ok {
                                    return Some(self.sema.types.intern_tuple(etys));
                                }
                            } else if let PatKind::TupleStruct(__ts) = &pat.kind && let TupleStructPat { path, elems, .. } = __ts.as_ref()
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
                                let saved_tgid = self.hint_target_gid.take();
                                let inner_ty = self.scan_stmts_for_var_hint(
                                    bname,
                                    rem_s,
                                    tail,
                                    block_expected,
                                );
                                self.hint_target_gid = saved_tgid;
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
                                            ie.span,
                                        )
                                    {
                                        return Some(ot);
                                    }
                                }
                            }
                            None
                        });
                        if let Some(ch) = as_chunks_hint {
                            found = Some(ch);
                            break;
                        }
                        if let PatKind::Slice(__sl) = &pat.kind
                            && let SlicePat {
                                prefix,
                                rest: None,
                                suffix,
                            } = __sl.as_ref()
                            && !prefix.is_empty()
                            && suffix.is_empty()
                            && let ExprKind::MethodCall(__mc) = &ie.kind
                            && let MethodCallExpr {
                                receiver, method, ..
                            } = __mc.as_ref()
                            && matches!(method.as_str(), "map" | "each_ref" | "each_mut")
                            && is_var_path(receiver, name)
                            && let Some(outer_ty) = self
                                .lookup_local(name)
                                .map(|(_, t)| t)
                                .or_else(|| self.hint_env.get(name).flatten())
                        {
                            let inner = self.sema.types.deref_inner(outer_ty).unwrap_or(outer_ty);
                            if let TypeKind::Slice(elem_ty) = *self.sema.types.get(inner) {
                                let arr_ty =
                                    self.sema.types.intern_array(elem_ty, prefix.len() as u64);
                                found = Some(self.sema.types.intern_ref(false, arr_ty));
                                break;
                            }
                        }
                        {
                            let closure_inner = match &ie.kind {
                                ExprKind::Unary {
                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                    expr: sub,
                                } => sub.as_ref(),
                                _ => ie,
                            };
                            if let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &closure_inner.kind
                                && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                                && expr_mentions_ident(cbody, name)
                                && let PatKind::Ident {
                                    name: cname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && cname != name
                                && cparams
                                    .iter()
                                    .any(|cp| cp.ty.as_ref().is_none_or(type_expr_has_infer))
                                && self.ctor_hint_depth < 3
                            {
                                self.ctor_hint_depth += 1;
                                let known_ph: Vec<Option<TypeId>> = cparams
                                    .iter()
                                    .map(|cp| {
                                        cp.ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                    })
                                    .collect();
                                let saved_kph = core::mem::replace(
                                    &mut self.closure_known_param_hints,
                                    known_ph,
                                );
                                let csig = self.infer_closure_sig_hint(cname, rem_s, tail, None);
                                self.closure_known_param_hints = saved_kph;
                                self.ctor_hint_depth -= 1;
                                if let Some((ps, _)) = csig {
                                    let cmark = self.hint_env.len();
                                    for (pi, cp) in cparams.iter().enumerate() {
                                        let pty = cp
                                            .ty
                                            .as_ref()
                                            .filter(|te| !type_expr_has_infer(te))
                                            .and_then(|te| {
                                                self.sema
                                                    .resolve_type(te, self.mod_id, self.self_ty)
                                                    .ok()
                                            })
                                            .or_else(|| ps.get(pi).copied());
                                        if let Some(pt) = pty {
                                            self.push_pat_hint_bindings(&cp.pat, pt, name);
                                        }
                                    }
                                    let saved_inf_ret = self.is_inferring_ret;
                                    self.is_inferring_ret = true;
                                    let cres = self.scan_expr_for_var_hint(name, cbody);
                                    self.is_inferring_ret = saved_inf_ret;
                                    self.hint_env.truncate(cmark);
                                    if let Some(t) = cres {
                                        if self.sema.types.is_unsized(t) {
                                            unsized_fallback = unsized_fallback.or(Some(t));
                                        } else {
                                            found = Some(t);
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(at) = eff_ann
                            && let Some(t) = self.unwrap_var_use(ie, name, at)
                        {
                            if self.sema.types.is_unsized(t)
                                && !(self.hint_prefer_slice
                                    && matches!(self.sema.types.get(t), TypeKind::Slice(_)))
                            {
                                unsized_fallback = unsized_fallback.or(Some(t));
                            } else {
                                found = Some(t);
                                break;
                            }
                        }
                        if let Some(t) = self.scan_expr_for_var_hint(name, ie) {
                            if self.sema.types.is_unsized(t)
                                && !(self.hint_prefer_slice
                                    && matches!(self.sema.types.get(t), TypeKind::Slice(_)))
                            {
                                unsized_fallback = unsized_fallback.or(Some(t));
                            } else {
                                found = Some(t);
                                break;
                            }
                        }
                        // Generic struct binding whose generic param `D` is constrained by a
                        // subsequent method call (e.g. `let mut m = Machine { active: &mut active };
                        // m.push_root(&mut monitor)` where `push_root<M: Monitor<Data = D>>`).
                        if let ExprKind::StructLit(__sl) = &ie.kind
                            && let StructLitExpr { path, fields, .. } = __sl.as_ref()
                            && let PatKind::Ident {
                                name: mname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && mname != name
                            && let Some(mgid) =
                                self.sema.resolve_generic_type_path(path, self.mod_id)
                            && let Some(t) = self.infer_var_from_generic_struct_let(
                                name, mname, mgid, fields, rem_s, tail,
                            )
                        {
                            if self.sema.types.is_unsized(t) {
                                unsized_fallback = unsized_fallback.or(Some(t));
                            } else {
                                found = Some(t);
                                break;
                            }
                        }
                        // Struct/tuple-struct destructuring binding of `name`:
                        // `let S { f } = name;` or `let &mut S { f } = name;` -> `name` is `S` / `&mut S`.
                        if ann.is_none()
                            && is_var_path(ie, name)
                            && let Some((ref_mut_opt, path)) = match &pat.kind {
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { path, .. } = __ts.as_ref();
                                    Some((None, path.as_slice()))
                                }
                                PatKind::Struct(__sp) => {
                                    let StructPat { path, .. } = __sp.as_ref();
                                    Some((None, path.as_slice()))
                                }
                                PatKind::Ref { mutable, inner } => match &inner.kind {
                                    PatKind::TupleStruct(__ts) => {
                                        let TupleStructPat { path, .. } = __ts.as_ref();
                                        Some((Some(*mutable), path.as_slice()))
                                    }
                                    PatKind::Struct(__sp) => {
                                        let StructPat { path, .. } = __sp.as_ref();
                                        Some((Some(*mutable), path.as_slice()))
                                    }
                                    _ => None,
                                },
                                _ => None,
                            }
                            && let Some(sty) =
                                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                        {
                            let res_ty = match ref_mut_opt {
                                Some(m) => self.sema.types.intern_ref(m, sty),
                                None => sty,
                            };
                            found = Some(res_ty);
                            break;
                        }
                        // Iterator local over an untyped range whose item type is constrained by
                        // downstream uses (e.g. `let candidates = (1..=3).filter(|&k| ... k == second);`).
                        if let PatKind::Ident {
                            name: it_name,
                            subpat: None,
                            ..
                        } = &pat.kind
                            && it_name != name
                            && let ExprKind::MethodCall(__mc) = &ie.kind
                            && let MethodCallExpr {
                                receiver: it_recv,
                                method: it_m,
                                args: it_args,
                                ..
                            } = __mc.as_ref()
                            && matches!(
                                it_m.as_str(),
                                "filter" | "map" | "flat_map" | "filter_map" | "inspect"
                            )
                            && it_args.len() == 1
                            && matches!(it_recv.kind, ExprKind::Range { .. })
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &it_args[0].kind
                            && cparams.len() == 1
                            && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, name))
                            && let Some(it_elem) = self.infer_iter_item_hint_from_uses(
                                it_name,
                                rem_s,
                                tail,
                                block_expected,
                            )
                        {
                            let pty = if matches!(it_m.as_str(), "filter" | "inspect") {
                                self.sema.types.intern_ref(false, it_elem)
                            } else {
                                it_elem
                            };
                            let mark = self.hint_env.len();
                            self.push_pat_hint_bindings(&cparams[0].pat, pty, name);
                            let res = self.scan_expr_for_var_hint(name, cbody);
                            self.hint_env.truncate(mark);
                            if let Some(t) = res {
                                if self.sema.types.is_unsized(t) {
                                    unsized_fallback = unsized_fallback.or(Some(t));
                                } else {
                                    found = Some(t);
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(eb) = else_blk
                        && let Some(t) =
                            self.scan_stmts_for_var_hint(name, &eb.stmts, eb.tail.as_deref(), None)
                    {
                        if self.sema.types.is_unsized(t) {
                            unsized_fallback = unsized_fallback.or(Some(t));
                        } else {
                            found = Some(t);
                            break;
                        }
                    }
                    if pat_binds_name(pat, name) {
                        if ann.is_none()
                            && init_mentions
                            && !scanned_ident_for_eff_ann
                            && let Some(ie) = init
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && bname == name
                            && self.ctor_hint_depth < 4
                        {
                            let is_same_type_clone = is_var_path(ie, name)
                                || matches!(
                                    &ie.kind,
                                    ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref(); method == "clone"
                                        && args.is_empty()
                                        && is_var_path(receiver, name) })
                                || matches!(
                                    &ie.kind,
                                    ExprKind::Call { callee, args }
                                        if args.len() == 1
                                            && matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if segs.last().map(String::as_str) == Some("clone")
                                            )
                                            && matches!(
                                                &args[0].kind,
                                                ExprKind::Unary {
                                                    op: UnaryOp::AddrOf,
                                                    expr: inner,
                                                } if is_var_path(inner, name)
                                            )
                                );
                            let prev_tgid = if is_same_type_clone {
                                self.hint_target_gid
                            } else {
                                self.hint_target_gid.take()
                            };
                            self.ctor_hint_depth += 1;
                            let bty_hint =
                                self.scan_stmts_for_var_hint(bname, rem_s, tail, block_expected);
                            self.ctor_hint_depth -= 1;
                            self.hint_target_gid = prev_tgid;
                            if let Some(bt) = bty_hint
                                && let Some(t) = self.unwrap_var_use(ie, name, bt)
                            {
                                if self.sema.types.is_unsized(t) {
                                    unsized_fallback = unsized_fallback.or(Some(t));
                                } else {
                                    found = Some(t);
                                }
                            }
                        }
                        break;
                    }
                    if ann.is_none()
                        && init_mentions
                        && let Some(ie) = init
                        && self.ctor_hint_depth < 4
                    {
                        if !scanned_ident_for_eff_ann
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && bname != name
                        {
                            let is_same_type_clone = is_var_path(ie, name)
                                || matches!(
                                    &ie.kind,
                                    ExprKind::MethodCall(__mc) if { let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref(); method == "clone"
                                        && args.is_empty()
                                        && is_var_path(receiver, name) })
                                || matches!(
                                    &ie.kind,
                                    ExprKind::Call { callee, args }
                                        if args.len() == 1
                                            && matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if segs.last().map(String::as_str) == Some("clone")
                                            )
                                            && matches!(
                                                &args[0].kind,
                                                ExprKind::Unary {
                                                    op: UnaryOp::AddrOf,
                                                    expr: inner,
                                                } if is_var_path(inner, name)
                                            )
                                );
                            let prev_tgid = if is_same_type_clone {
                                self.hint_target_gid
                            } else {
                                self.hint_target_gid.take()
                            };
                            self.ctor_hint_depth += 1;
                            let bty_hint =
                                self.scan_stmts_for_var_hint(bname, rem_s, tail, block_expected);
                            self.ctor_hint_depth -= 1;
                            self.hint_target_gid = prev_tgid;
                            if let Some(bt) = bty_hint
                                && let Some(t) = self.unwrap_var_use(ie, name, bt)
                            {
                                if self.sema.types.is_unsized(t) {
                                    unsized_fallback = unsized_fallback.or(Some(t));
                                } else {
                                    found = Some(t);
                                    break;
                                }
                            }
                        } else if let PatKind::Tuple { elems: pat_es, .. } = &pat.kind {
                            fn find_tuple_with_var<'a>(
                                e: &'a Expr,
                                name: &str,
                                arity: usize,
                            ) -> Option<&'a [Expr]> {
                                match &e.kind {
                                    ExprKind::Tuple(es)
                                        if es.len() == arity
                                            && es.iter().any(|x| expr_mentions_ident(x, name)) =>
                                    {
                                        Some(es.as_slice())
                                    }
                                    ExprKind::Block { block, .. } => block
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_tuple_with_var(t, name, arity)),
                                    ExprKind::Match { arms, .. } => arms
                                        .iter()
                                        .find_map(|a| find_tuple_with_var(&a.body, name, arity)),
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => then_blk
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_tuple_with_var(t, name, arity))
                                        .or_else(|| {
                                            else_expr
                                                .as_deref()
                                                .and_then(|ee| find_tuple_with_var(ee, name, arity))
                                        }),
                                    ExprKind::IfLet(__il) => {
                                        let IfLetExpr {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } = __il.as_ref();
                                        then_blk
                                            .tail
                                            .as_deref()
                                            .and_then(|t| find_tuple_with_var(t, name, arity))
                                            .or_else(|| {
                                                else_expr.as_deref().and_then(|ee| {
                                                    find_tuple_with_var(ee, name, arity)
                                                })
                                            })
                                    }
                                    _ => None,
                                }
                            }
                            if let Some(init_es) = find_tuple_with_var(ie, name, pat_es.len()) {
                                for (pe, e) in pat_es.iter().zip(init_es.iter()) {
                                    if expr_mentions_ident(e, name)
                                        && let PatKind::Ident {
                                            name: bname,
                                            subpat: None,
                                            ..
                                        } = &pe.kind
                                        && bname != name
                                    {
                                        let prev_tgid = self.hint_target_gid.take();
                                        self.ctor_hint_depth += 1;
                                        let bty_hint = self.scan_stmts_for_var_hint(
                                            bname,
                                            rem_s,
                                            tail,
                                            block_expected,
                                        );
                                        self.ctor_hint_depth -= 1;
                                        self.hint_target_gid = prev_tgid;
                                        if let Some(bt) = bty_hint
                                            && let Some(t) = self.unwrap_var_use(e, name, bt)
                                        {
                                            if self.sema.types.is_unsized(t) {
                                                unsized_fallback = unsized_fallback.or(Some(t));
                                            } else {
                                                found = Some(t);
                                                break;
                                            }
                                        }
                                    }
                                }
                                if found.is_some() {
                                    break;
                                }
                            }
                        }
                    }
                    if !binds_later {
                        continue;
                    }
                    let is_untyped_vec_block = |ie: &Expr| -> bool {
                        let ExprKind::Block { block, .. } = &ie.kind else {
                            return false;
                        };
                        let is_vec_blk = block.tail.as_deref().is_some_and(|t| {
                            is_var_path(t, "__v")
                                || is_var_path(t, "__vec_lit")
                                || is_var_path(t, "__vec_buf")
                        });
                        is_vec_blk
                            && (super::super::ast_util::expr_has_untyped_num_lit(ie)
                                || block.stmts.iter().any(|st| match &st.kind {
                                    StmtKind::Let(__ls)
                                        if let LetStmt { init: Some(vi), .. } = __ls.as_ref() =>
                                    {
                                        super::super::ast_util::expr_has_untyped_num_lit(vi)
                                    }
                                    StmtKind::Expr { expr, .. } => {
                                        super::super::ast_util::expr_has_untyped_num_lit(expr)
                                    }
                                    _ => false,
                                }))
                    };
                    let bty_opt = ann
                        .or_else(|| {
                            init.as_ref()
                                .filter(|ie| !is_untyped_vec_block(ie))
                                .and_then(|ie| self.quick_infer_expr_ty(ie))
                        })
                        .or_else(|| {
                            let ExprKind::Closure {
                                params: cparams,
                                ret: cret,
                                body: cbody,
                                ..
                            } = &init.as_ref()?.kind
                            else {
                                return None;
                            };
                            let rty = match cret {
                                Some(rt) if !type_expr_has_infer(rt) => {
                                    self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()?
                                }
                                _ => self.quick_infer_expr_ty(cbody)?,
                            };
                            let mut p_tys = Vec::with_capacity(cparams.len());
                            for cp in cparams {
                                let pt = cp
                                    .ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        let PatKind::Ident {
                                            name: pn,
                                            subpat: None,
                                            ..
                                        } = &cp.pat.kind
                                        else {
                                            return None;
                                        };
                                        if self.ctor_hint_depth < 6 {
                                            self.ctor_hint_depth += 1;
                                            let h = self.scan_expr_for_var_hint(pn, cbody);
                                            self.ctor_hint_depth -= 1;
                                            h
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(TY_NEVER);
                                p_tys.push(pt);
                            }
                            Some(self.sema.types.intern_fn_ptr(FnPtrType {
                                params: p_tys,
                                ret: rty,
                                is_c_abi: false,
                                is_variadic: false,
                            }))
                        })
                        .or_else(|| {
                            let partial_te = ty.as_ref()?;
                            let ie = init.as_ref()?;
                            let TypeExprKind::Path { segs: tsegs, .. } = &partial_te.kind else {
                                return None;
                            };
                            let ExprKind::MethodCall(__mc) = &ie.kind
                            else {
                                return None;
                            }; let MethodCallExpr {
                                receiver: crecv,
                                method: cm,
                                args: cargs,
                                ..
                            } = __mc.as_ref();
                            if cm != "collect" || !cargs.is_empty() {
                                return None;
                            }
                            let raw_gid =
                                self.sema.resolve_generic_type_path(tsegs, self.mod_id)?;
                            let elem_ty = self.infer_for_iter_elem_ty(crecv, false)?;
                            self.instantiate_collect_container(raw_gid, elem_ty, ie.span)
                        })
                        .or_else(|| {
                            let ie = init.as_ref()?;
                            let is_iter_adapter = match &ie.kind {
                                ExprKind::MethodCall(__mc) => { let MethodCallExpr { method, .. } = __mc.as_ref(); matches!(
                                    method.as_str(),
                                    "filter"
                                        | "map"
                                        | "flat_map"
                                        | "filter_map"
                                        | "skip"
                                        | "take"
                                        | "step_by"
                                        | "peekable"
                                        | "fuse"
                                        | "inspect"
                                        | "rev"
                                        | "enumerate"
                                        | "zip"
                                        | "chain"
                                        | "cloned"
                                        | "copied"
                                ) },
                                ExprKind::Call { callee, .. } => matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if matches!(
                                            segs.last().map(String::as_str),
                                            Some("zip" | "once" | "repeat")
                                        )
                                ),
                                _ => false,
                            };
                            if !is_iter_adapter {
                                return None;
                            }
                            let elem_ty = self.infer_for_iter_elem_ty(ie, false)?;
                            if self.sema.types.is_unsized(elem_ty) {
                                return None;
                            }
                            let empty_gid = self.sema.resolve_generic_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("iter"),
                                    String::from("Empty"),
                                ],
                                self.mod_id,
                            )?;
                            self.sema
                                .instantiate_generic_type_mono(
                                    empty_gid,
                                    vec![MonoArg::Type(elem_ty)],
                                    ie.span,
                                )
                                .ok()
                        })
                        .or_else(|| {
                            if let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                                && bname != name
                                && !self.hint_env.contains_key(bname)
                                && let Some(ie) = init
                                && (is_untyped_int_expr(ie)
                                    || is_untyped_float_expr(ie)
                                    || super::super::ast_util::is_bare_none_path(ie)
                                    || self.extract_unannotated_ctor_gid(ie).is_some())
                            {
                                if let (Some(te), Some(exp)) = (tail, block_expected)
                                    && !rem_s.iter().any(|s| {
                                        matches!(&s.kind, StmtKind::Let(__ls) if { let LetStmt { pat, .. } = __ls.as_ref(); pat_binds_name(pat, bname) })
                                    })
                                    && let Some(t) = self.unwrap_var_use(te, bname, exp)
                                {
                                    return Some(t);
                                }
                                if self.ctor_hint_depth < 4
                                    && stmts_mention_both(
                                        &stmts[idx_s + 1..scan_end],
                                        if tail_mentions { tail } else { None },
                                        name,
                                        bname,
                                    )
                                {
                                    self.ctor_hint_depth += 1;
                                    let next_tgid = ty
                                        .as_ref()
                                        .and_then(|te| match &te.kind {
                                            TypeExprKind::Path { segs, .. } => self
                                                .sema
                                                .resolve_generic_type_path(segs, self.mod_id)
                                                .map(|g| self.unwrap_generic_type_alias(g)),
                                            _ => None,
                                        })
                                        .or_else(|| self.extract_unannotated_ctor_gid(ie))
                                        .or_else(|| match &ie.kind {
                                            ExprKind::Call { callee, args } if args.len() == 1 => {
                                                if let ExprKind::Path { segs, args: __pa } = &callee.kind
                                                    && __pa.parent_ty_args().is_empty()
                                                    && __pa.ty_args().is_empty()
                                                    && segs.last().map(String::as_str)
                                                        == Some("Some")
                                                {
                                                    self.sema.core_option_gid()
                                                } else {
                                                    None
                                                }
                                            }
                                            ExprKind::Path { segs, args: __pa } if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && segs.last().map(String::as_str)
                                                    == Some("None") =>
                                            {
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::MethodCall(_)
                                                if self.hint_target_gid.is_some() =>
                                            {
                                                let mut chain: Vec<&str> = Vec::new();
                                                let mut cur_e = ie;
                                                while let ExprKind::MethodCall(__mc) = &cur_e.kind && let MethodCallExpr {
                                                    receiver,
                                                    method,
                                                    ..
                                                } = __mc.as_ref()
                                                {
                                                    chain.push(method.as_str());
                                                    cur_e = receiver.as_ref();
                                                }
                                                if is_var_path(cur_e, name) {
                                                    let mut cur_gid = self.unwrap_generic_type_alias(
                                                        self.hint_target_gid.unwrap(),
                                                    );
                                                    let mut ok_chain = true;
                                                    for &m in chain.iter().rev() {
                                                        let next_g = if let Some((_, imp, fdecl, _)) =
                                                            self.sema
                                                                .find_generic_impl_for_type_template(
                                                                    cur_gid, m,
                                                                )
                                                            && let Some(TypeExpr {
                                                                kind:
                                                                    TypeExprKind::Path {
                                                                        segs: rsegs,
                                                                        ..
                                                                    },
                                                                ..
                                                            }) = &fdecl.ret
                                                        {
                                                            if rsegs.as_slice() == ["Self"] {
                                                                Some(cur_gid)
                                                            } else {
                                                                self.sema
                                                                    .resolve_generic_type_path(
                                                                        rsegs, imp.mod_id,
                                                                    )
                                                                    .map(|g| {
                                                                        self.unwrap_generic_type_alias(
                                                                            g,
                                                                        )
                                                                    })
                                                            }
                                                        } else {
                                                            self.sema.sync_trait_impl_index();
                                                            let cands = self
                                                                .sema
                                                                .trait_impl_by_generic_target
                                                                .get(&(cur_gid, String::from(m)))
                                                                .cloned()
                                                                .unwrap_or_default();
                                                            cands.into_iter().find_map(|ti_idx| {
                                                                let imp_mod = self.sema.trait_impls
                                                                    [ti_idx]
                                                                    .mod_id;
                                                                let rsegs = self.sema.trait_impls
                                                                    [ti_idx]
                                                                    .block
                                                                    .items
                                                                    .iter()
                                                                    .find_map(|it| match &it.kind {
                                                                        ItemKind::Fn(f)
                                                                            if f.name == m =>
                                                                        {
                                                                            match f
                                                                                .ret
                                                                                .as_ref()
                                                                                .map(|r| &r.kind)
                                                                            {
                                                                                Some(
                                                                                    TypeExprKind::Path {
                                                                                        segs,
                                                                                        ..
                                                                                    },
                                                                                ) => Some(
                                                                                    segs.clone(),
                                                                                ),
                                                                                _ => None,
                                                                            }
                                                                        }
                                                                        _ => None,
                                                                    })?;
                                                                if rsegs.as_slice() == ["Self"] {
                                                                    Some(cur_gid)
                                                                } else {
                                                                    self.sema
                                                                        .resolve_generic_type_path(
                                                                            &rsegs, imp_mod,
                                                                        )
                                                                        .map(|g| {
                                                                            self.unwrap_generic_type_alias(
                                                                                g,
                                                                            )
                                                                        })
                                                                }
                                                            })
                                                        };
                                                        if let Some(ng) = next_g {
                                                            cur_gid = ng;
                                                        } else {
                                                            ok_chain = false;
                                                            break;
                                                        }
                                                    }
                                                    ok_chain.then_some(cur_gid)
                                                } else {
                                                    None
                                                }
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                            is_var_path(ie, name)
                                                .then_some(self.hint_target_gid)
                                                .flatten()
                                        });
                                    let saved_tgid =
                                        core::mem::replace(&mut self.hint_target_gid, next_tgid);
                                    let h = self.scan_stmts_for_var_hint(
                                        bname,
                                        rem_s,
                                        tail,
                                        block_expected,
                                    );
                                    self.hint_target_gid = saved_tgid;
                                    self.ctor_hint_depth -= 1;
                                    return h;
                                }
                            }
                            if let Some(ie) = init
                                && matches!(ie.kind, ExprKind::MethodCall(_))
                                && let Some(elem_ty) = self.infer_for_iter_elem_ty(ie, false)
                                && !self.sema.types.is_unsized(elem_ty)
                                && let Some(vgid) = self.sema.core_vec_gid()
                            {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem_ty)],
                                        ie.span,
                                    )
                                    .ok();
                            }
                            None
                        });
                    if let Some(bty) = bty_opt {
                        self.push_pat_hint_bindings(pat, bty, name);
                    } else {
                        fn push_shadow_none(p: &Pat, skip: &str, out: &mut super::super::HintEnv) {
                            match &p.kind {
                                PatKind::Ident {
                                    name: bn, subpat, ..
                                } => {
                                    if bn != skip {
                                        out.push((bn.clone(), None));
                                    }
                                    if let Some(sp) = subpat {
                                        push_shadow_none(sp, skip, out);
                                    }
                                }
                                PatKind::Tuple { elems, .. } => {
                                    for e in elems {
                                        push_shadow_none(e, skip, out);
                                    }
                                }
                                PatKind::TupleStruct(__ts) => {
                                    let TupleStructPat { elems, .. } = __ts.as_ref();
                                    for e in elems {
                                        push_shadow_none(e, skip, out);
                                    }
                                }
                                PatKind::Struct(__sp) => {
                                    let StructPat { fields, .. } = __sp.as_ref();
                                    for f in fields {
                                        push_shadow_none(&f.pat, skip, out);
                                    }
                                }
                                PatKind::Ref { inner, .. } => push_shadow_none(inner, skip, out),
                                PatKind::Or(ps) => {
                                    if let Some(first) = ps.first() {
                                        push_shadow_none(first, skip, out);
                                    }
                                }
                                _ => {}
                            }
                        }
                        push_shadow_none(pat, name, &mut self.hint_env);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let ExprKind::Assign { lhs, rhs } = &expr.kind
                        && let ExprKind::Path { segs, args: __pa } = &lhs.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                        && segs[0] != name
                        && self.hint_env.get(&segs[0]).is_some_and(|t| t.is_none())
                        && let Some(rt) = self.quick_infer_expr_ty(rhs)
                    {
                        self.hint_env.set_latest(&segs[0], Some(rt));
                    }
                    if !expr_mentions_ident(expr, name) {
                        continue;
                    }
                    if let Some(t) = self.scan_expr_for_var_hint(name, expr) {
                        if self.sema.types.is_unsized(t)
                            && !(self.hint_prefer_slice
                                && matches!(self.sema.types.get(t), TypeKind::Slice(_)))
                        {
                            unsized_fallback = unsized_fallback.or(Some(t));
                        } else {
                            found = Some(t);
                            break;
                        }
                    }
                    if push_untyped_fallback.is_none()
                        && let ExprKind::MethodCall(__mc) = &expr.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                        && method == "push"
                        && args.len() == 1
                        && is_var_path(receiver, name)
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        let et = if is_untyped_int_expr(&args[0]) {
                            Some(TY_I32)
                        } else if is_untyped_float_expr(&args[0]) {
                            Some(TY_F64)
                        } else if matches!(
                            &args[0].kind,
                            ExprKind::Tuple(es)
                                if es.iter().any(|e| is_untyped_int_expr(e) || is_untyped_float_expr(e))
                        ) {
                            self.quick_infer_expr_ty(&args[0])
                        } else {
                            None
                        };
                        if let Some(et) = et {
                            push_untyped_fallback = self
                                .sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                }
                StmtKind::Item(it) => match &it.kind {
                    ItemKind::Static(s) => {
                        if let Ok(sty) = self.sema.resolve_type(&s.ty, self.mod_id, self.self_ty)
                            && s.name != name
                        {
                            self.hint_env.push((s.name.clone(), Some(sty)));
                        }
                    }
                    ItemKind::Const(c) => {
                        if let Ok(cty) = self.sema.resolve_type(&c.ty, self.mod_id, self.self_ty)
                            && c.name != name
                        {
                            self.hint_env.push((c.name.clone(), Some(cty)));
                        }
                    }
                    ItemKind::Fn(f) if f.generics.is_empty() && f.name != name => {
                        let mut ptys = Vec::with_capacity(f.params.len());
                        let mut ok = true;
                        for p in &f.params {
                            if let FnParam::Typed { ty, .. } = p
                                && let Ok(pt) =
                                    self.sema.resolve_type(ty, self.mod_id, self.self_ty)
                            {
                                ptys.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            let rty = f
                                .ret
                                .as_ref()
                                .and_then(|rt| {
                                    self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()
                                })
                                .unwrap_or(TY_UNIT);
                            let fp = self.sema.types.intern_fn_ptr(FnPtrType {
                                params: ptys,
                                ret: rty,
                                is_c_abi: false,
                                is_variadic: f.is_variadic,
                            });
                            self.hint_env.push((f.name.clone(), Some(fp)));
                        }
                    }
                    ItemKind::ExternBlock(eb) => {
                        for eitem in &eb.items {
                            if let ItemKind::Fn(ef) = &eitem.kind
                                && ef.name != name
                            {
                                let mut ptys = Vec::with_capacity(ef.params.len());
                                let mut ok = true;
                                for p in &ef.params {
                                    if let FnParam::Typed { ty, .. } = p
                                        && let Ok(pt) =
                                            self.sema.resolve_type(ty, self.mod_id, self.self_ty)
                                    {
                                        ptys.push(pt);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                if ok {
                                    let rty = ef
                                        .ret
                                        .as_ref()
                                        .and_then(|rt| {
                                            self.sema
                                                .resolve_type(rt, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .unwrap_or(TY_UNIT);
                                    let fp = self.sema.types.intern_fn_ptr(FnPtrType {
                                        params: ptys,
                                        ret: rty,
                                        is_c_abi: true,
                                        is_variadic: ef.is_variadic,
                                    });
                                    self.hint_env.push((ef.name.clone(), Some(fp)));
                                }
                            }
                        }
                    }
                    _ => {}
                },
            }
        }
        if found.is_none()
            && !shadowed
            && let Some(te) = tail
        {
            if let Some(exp) = block_expected
                && let Some(t) = self.unwrap_var_use(te, name, exp)
            {
                found = Some(t);
            } else if let Some(exp) = block_expected
                && exp != TY_UNIT
                && let ExprKind::Loop { body: lb, .. } = &te.kind
            {
                fn scan_loop_breaks(
                    this: &mut BodyChecker<'_>,
                    name: &str,
                    exp: TypeId,
                    blk: &Block,
                ) -> Option<TypeId> {
                    fn scan_e(
                        this: &mut BodyChecker<'_>,
                        name: &str,
                        exp: TypeId,
                        e: &Expr,
                    ) -> Option<TypeId> {
                        match &e.kind {
                            ExprKind::Break {
                                label: None,
                                value: Some(v),
                            } => this.unwrap_var_use(v, name, exp),
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => scan_loop_breaks(this, name, exp, then_blk).or_else(|| {
                                else_expr
                                    .as_deref()
                                    .and_then(|ee| scan_e(this, name, exp, ee))
                            }),
                            ExprKind::IfLet(__il) => {
                                let IfLetExpr {
                                    then_blk,
                                    else_expr,
                                    ..
                                } = __il.as_ref();
                                scan_loop_breaks(this, name, exp, then_blk).or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|ee| scan_e(this, name, exp, ee))
                                })
                            }
                            ExprKind::Match { arms, .. } => {
                                arms.iter().find_map(|a| scan_e(this, name, exp, &a.body))
                            }
                            ExprKind::Block { block, .. } => {
                                scan_loop_breaks(this, name, exp, block)
                            }
                            _ => None,
                        }
                    }
                    for st in &blk.stmts {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => {
                                if let Some(t) = scan_e(this, name, exp, expr) {
                                    return Some(t);
                                }
                            }
                            StmtKind::Let(__ls)
                                if let LetStmt {
                                    init: Some(ie),
                                    else_blk,
                                    ..
                                } = __ls.as_ref() =>
                            {
                                if let Some(t) = scan_e(this, name, exp, ie) {
                                    return Some(t);
                                }
                                if let Some(eb) = else_blk
                                    && let Some(t) = scan_loop_breaks(this, name, exp, eb)
                                {
                                    return Some(t);
                                }
                            }
                            _ => {}
                        }
                    }
                    blk.tail.as_deref().and_then(|t| scan_e(this, name, exp, t))
                }
                found = scan_loop_breaks(self, name, exp, lb)
                    .or_else(|| self.scan_expr_for_var_hint(name, te));
            } else {
                found = self.scan_expr_for_var_hint(name, te);
            }
        }
        if found.is_none() {
            found = unsized_fallback.or(push_untyped_fallback);
        }
        // Tuple-field fallback: e.g. `let z0 = widening_mul_fixed(x0, y0); ... s1.borrowing_sub(&z0.1, c);`.
        if found.is_none() && self.ctor_hint_depth < 3 {
            fn field_idx_of(e: &Expr, var: &str) -> Option<(usize, bool)> {
                match &e.kind {
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr: inner,
                    } => field_idx_of(inner, var).map(|(i, _)| (i, true)),
                    ExprKind::Field {
                        base,
                        field: FieldName::Index(i),
                    } if is_var_path(base, var) && (*i == 0 || *i == 1) => {
                        Some((*i as usize, false))
                    }
                    _ => None,
                }
            }
            let mut has_f0 = false;
            let mut has_f1 = false;
            fn scan_has_fields(e: &Expr, var: &str, f0: &mut bool, f1: &mut bool) {
                match &e.kind {
                    ExprKind::Field {
                        base,
                        field: FieldName::Index(i),
                    } if is_var_path(base, var) => {
                        if *i == 0 {
                            *f0 = true;
                        } else if *i == 1 {
                            *f1 = true;
                        }
                    }
                    ExprKind::Unary { expr, .. }
                    | ExprKind::Try(expr)
                    | ExprKind::Cast { expr, .. }
                    | ExprKind::Field { base: expr, .. } => scan_has_fields(expr, var, f0, f1),
                    ExprKind::Assign { lhs, rhs }
                    | ExprKind::CompoundAssign { lhs, rhs, .. }
                    | ExprKind::Binary { lhs, rhs, .. } => {
                        scan_has_fields(lhs, var, f0, f1);
                        scan_has_fields(rhs, var, f0, f1);
                    }
                    ExprKind::Call { callee, args } => {
                        scan_has_fields(callee, var, f0, f1);
                        for a in args {
                            scan_has_fields(a, var, f0, f1);
                        }
                    }
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                        scan_has_fields(receiver, var, f0, f1);
                        for a in args {
                            scan_has_fields(a, var, f0, f1);
                        }
                    }
                    ExprKind::Tuple(es) | ExprKind::Array(es) => {
                        for x in es {
                            scan_has_fields(x, var, f0, f1);
                        }
                    }
                    _ => {}
                }
            }
            for st in &stmts[..scan_end] {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        scan_has_fields(expr, name, &mut has_f0, &mut has_f1)
                    }
                    StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                        scan_has_fields(ie, name, &mut has_f0, &mut has_f1)
                    }
                    _ => {}
                }
            }
            if has_f0 && has_f1 {
                let mut slots: [Option<TypeId>; 2] = [None, None];
                self.ctor_hint_depth += 1;
                for _pass in 0..2 {
                    for (si, st) in stmts[..scan_end].iter().enumerate() {
                        match &st.kind {
                            StmtKind::Let(__ls)
                                if let LetStmt {
                                    pat:
                                        Pat {
                                            kind: PatKind::Tuple { elems, .. },
                                            ..
                                        },
                                    init:
                                        Some(Expr {
                                            kind: ExprKind::Tuple(es),
                                            ..
                                        }),
                                    ..
                                } = __ls.as_ref()
                                    && elems.len() == es.len() =>
                            {
                                for (ep, ie) in elems.iter().zip(es.iter()) {
                                    if let PatKind::Ident {
                                        name: ename,
                                        subpat: None,
                                        ..
                                    } = &ep.kind
                                        && ename != name
                                    {
                                        if let Some((fi, false)) = field_idx_of(ie, name)
                                            && let Some(ft) = slots[fi]
                                        {
                                            self.hint_env.push((ename.clone(), Some(ft)));
                                        } else if self
                                            .hint_env
                                            .get(ename)
                                            .is_none_or(|t| t.is_none())
                                            && let Some(et) = self.scan_stmts_for_var_hint(
                                                ename,
                                                &stmts[si + 1..scan_end],
                                                tail,
                                                None,
                                            )
                                        {
                                            self.hint_env.push((ename.clone(), Some(et)));
                                        }
                                    }
                                }
                            }
                            StmtKind::Expr { expr, .. } => {
                                let mc = match &expr.kind {
                                    ExprKind::Assign { rhs, .. } => rhs.as_ref(),
                                    _ => expr,
                                };
                                if let ExprKind::MethodCall(__mc) = &mc.kind
                                    && let MethodCallExpr {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = __mc.as_ref()
                                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                                    && let Some((_, imp_subst, fdecl, _, imp_mod, _)) =
                                        self.sema.find_generic_impl_method(rty, method)
                                {
                                    for (p, a) in fdecl.params.iter().skip(1).zip(args.iter()) {
                                        if let FnParam::Typed { ty: pte, .. } = p
                                            && let Some(pty) = self.try_resolve_under(
                                                pte,
                                                imp_mod,
                                                Some(rty),
                                                Some(&imp_subst),
                                                &BTreeMap::new(),
                                                &BTreeMap::new(),
                                            )
                                        {
                                            if let Some((fi, is_ref)) = field_idx_of(a, name)
                                                && slots[fi].is_none()
                                            {
                                                let fty = if is_ref {
                                                    self.sema.types.deref_inner(pty).unwrap_or(pty)
                                                } else {
                                                    pty
                                                };
                                                slots[fi] = Some(fty);
                                            } else if let ExprKind::Tuple(aes) = &a.kind
                                                && let TypeKind::Tuple(ptup) =
                                                    self.sema.types.get(pty).clone()
                                                && aes.len() == ptup.elems.len()
                                            {
                                                for (ae, &pety) in aes.iter().zip(ptup.elems.iter())
                                                {
                                                    if let Some((fi, is_ref)) =
                                                        field_idx_of(ae, name)
                                                        && slots[fi].is_none()
                                                    {
                                                        let fty = if is_ref {
                                                            self.sema
                                                                .types
                                                                .deref_inner(pety)
                                                                .unwrap_or(pety)
                                                        } else {
                                                            pety
                                                        };
                                                        slots[fi] = Some(fty);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    if slots[0].is_some() && slots[1].is_some() {
                        break;
                    }
                }
                self.ctor_hint_depth -= 1;
                if let (Some(t0), Some(t1)) = (slots[0], slots[1]) {
                    found = Some(self.sema.types.intern_tuple(vec![t0, t1]));
                } else if let Some((known_idx, known_ty)) = match (slots[0], slots[1]) {
                    (Some(t0), None) => Some((0usize, t0)),
                    (None, Some(t1)) => Some((1usize, t1)),
                    _ => None,
                } && let Some((ret_mod, ret_gens, ret_elems)) =
                    self.hint_call_ret_tuple.clone()
                    && ret_elems.len() == 2
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_elems[known_idx],
                        known_ty,
                        &ret_gens,
                        &mut inf_t,
                        &mut inf_c,
                        ret_mod,
                        None,
                    );
                    if let Some(other_ty) = self.try_resolve_under(
                        &ret_elems[1 - known_idx],
                        ret_mod,
                        None,
                        None,
                        &inf_t,
                        &inf_c,
                    ) {
                        let pair = if known_idx == 0 {
                            vec![known_ty, other_ty]
                        } else {
                            vec![other_ty, known_ty]
                        };
                        found = Some(self.sema.types.intern_tuple(pair));
                    }
                }
            }
        }
        if found.is_none()
            && self
                .hint_target_gid
                .is_none_or(|g| Some(g) == self.sema.core_option_gid())
            && let Some(ogid) = self.sema.core_option_gid()
            && (stmts[..scan_end].iter().any(|st| match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    expr_mentions_ident(expr, "Left") || expr_mentions_ident(expr, "Right")
                }
                StmtKind::Let(__ls) => {
                    let LetStmt { init, else_blk, .. } = __ls.as_ref();
                    init.as_ref().is_some_and(|e| {
                        expr_mentions_ident(e, "Left") || expr_mentions_ident(e, "Right")
                    }) || else_blk.as_ref().is_some_and(|eb| {
                        eb.stmts.iter().any(|s| match &s.kind {
                            StmtKind::Expr { expr, .. } => {
                                expr_mentions_ident(expr, "Left")
                                    || expr_mentions_ident(expr, "Right")
                            }
                            _ => false,
                        })
                    })
                }
                StmtKind::Item(_) => false,
            }) || (tail_mentions
                && tail.is_some_and(|t| {
                    expr_mentions_ident(t, "Left") || expr_mentions_ident(t, "Right")
                })))
        {
            fn collect_either_assigns(
                this: &mut BodyChecker<'_>,
                name: &str,
                e: &Expr,
                either_gid: &mut Option<GenericTypeId>,
                left_ty: &mut Option<TypeId>,
                right_ty: &mut Option<TypeId>,
            ) {
                match &e.kind {
                    ExprKind::Assign { lhs, rhs } if is_var_path(lhs, name) => {
                        if let ExprKind::Call { callee, args } = &rhs.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, args: __pa } = &callee.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && segs.last().map(String::as_str) == Some("Some")
                            && let ExprKind::Call {
                                callee: ec,
                                args: ea,
                            } = &args[0].kind
                            && ea.len() == 1
                            && let ExprKind::Path {
                                segs: esegs,
                                args: __pa,
                            } = &ec.kind
                            && __pa.parent_ty_args().is_empty()
                            && __pa.ty_args().is_empty()
                            && let Some((egid, vidx)) = this
                                .sema
                                .resolve_generic_enum_variant_path(esegs, this.mod_id)
                            && this.sema.generic_types[egid.0 as usize].generics.len() == 2
                            && let Some(inner_t) = this.quick_infer_expr_ty(&ea[0])
                            && (either_gid.is_none() || *either_gid == Some(egid))
                        {
                            *either_gid = Some(egid);
                            if vidx == 0 && left_ty.is_none() {
                                *left_ty = Some(inner_t);
                            } else if vidx == 1 && right_ty.is_none() {
                                *right_ty = Some(inner_t);
                            }
                        }
                    }
                    ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                    }
                    ExprKind::While(__wh) => {
                        let WhileExpr { body: block, .. } = __wh.as_ref();
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                    }
                    ExprKind::For(__fe) => {
                        let ForExpr { body: block, .. } = __fe.as_ref();
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &block.stmts,
                            block.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                    }
                    ExprKind::If {
                        then_blk,
                        else_expr,
                        ..
                    } => {
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                        if let Some(ee) = else_expr {
                            collect_either_assigns(this, name, ee, either_gid, left_ty, right_ty);
                        }
                    }
                    ExprKind::IfLet(__il) => {
                        let IfLetExpr {
                            pat,
                            scrutinee,
                            then_blk,
                            else_expr,
                        } = __il.as_ref();
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                        this.hint_env.truncate(mark);
                        if let Some(ee) = else_expr {
                            collect_either_assigns(this, name, ee, either_gid, left_ty, right_ty);
                        }
                    }
                    ExprKind::WhileLet(__wl) => {
                        let WhileLetExpr {
                            pat,
                            scrutinee,
                            body,
                            ..
                        } = __wl.as_ref();
                        let mark = this.hint_env.len();
                        if let Some(sty) = this.quick_infer_expr_ty(scrutinee) {
                            this.push_pat_hint_bindings(pat, sty, name);
                        }
                        collect_either_assigns_stmts(
                            this,
                            name,
                            &body.stmts,
                            body.tail.as_deref(),
                            either_gid,
                            left_ty,
                            right_ty,
                        );
                        this.hint_env.truncate(mark);
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        let sty = this.quick_infer_expr_ty(scrutinee);
                        for arm in arms {
                            let mark = this.hint_env.len();
                            if let Some(st) = sty {
                                this.push_pat_hint_bindings(&arm.pat, st, name);
                            }
                            collect_either_assigns(
                                this, name, &arm.body, either_gid, left_ty, right_ty,
                            );
                            this.hint_env.truncate(mark);
                        }
                    }
                    _ => {}
                }
            }
            fn collect_either_assigns_stmts(
                this: &mut BodyChecker<'_>,
                name: &str,
                stmts: &[Stmt],
                tail: Option<&Expr>,
                either_gid: &mut Option<GenericTypeId>,
                left_ty: &mut Option<TypeId>,
                right_ty: &mut Option<TypeId>,
            ) {
                let mark = this.hint_env.len();
                for st in stmts {
                    match &st.kind {
                        StmtKind::Let(__ls) => {
                            let LetStmt {
                                pat,
                                ty,
                                init,
                                else_blk,
                            } = __ls.as_ref();
                            let bt = ty
                                .as_ref()
                                .filter(|te| !type_expr_has_infer(te))
                                .and_then(|te| {
                                    this.sema.resolve_type(te, this.mod_id, this.self_ty).ok()
                                })
                                .or_else(|| {
                                    init.as_ref().and_then(|ie| this.quick_infer_expr_ty(ie))
                                });
                            if let Some(bt) = bt {
                                this.push_pat_hint_bindings(pat, bt, name);
                            }
                            if let Some(ie) = init {
                                collect_either_assigns(
                                    this, name, ie, either_gid, left_ty, right_ty,
                                );
                            }
                            if let Some(eb) = else_blk {
                                collect_either_assigns_stmts(
                                    this,
                                    name,
                                    &eb.stmts,
                                    eb.tail.as_deref(),
                                    either_gid,
                                    left_ty,
                                    right_ty,
                                );
                            }
                        }
                        StmtKind::Expr { expr, .. } => {
                            collect_either_assigns(this, name, expr, either_gid, left_ty, right_ty);
                        }
                        StmtKind::Item(_) => {}
                    }
                }
                if let Some(te) = tail {
                    collect_either_assigns(this, name, te, either_gid, left_ty, right_ty);
                }
                this.hint_env.truncate(mark);
            }
            let mut either_gid = None;
            let mut left_ty = None;
            let mut right_ty = None;
            collect_either_assigns_stmts(
                self,
                name,
                &stmts[..scan_end],
                if tail_mentions { tail } else { None },
                &mut either_gid,
                &mut left_ty,
                &mut right_ty,
            );
            if let (Some(egid), Some(lt), Some(rt)) = (either_gid, left_ty, right_ty)
                && let Ok(ety) = self.sema.instantiate_generic_type_mono(
                    egid,
                    vec![MonoArg::Type(lt), MonoArg::Type(rt)],
                    Span::default(),
                )
                && let Ok(oty) = self.sema.instantiate_generic_type_mono(
                    ogid,
                    vec![MonoArg::Type(ety)],
                    Span::default(),
                )
            {
                found = Some(oty);
            }
        }
        self.hint_env.truncate(env_mark);
        found
    }

    pub(in crate::rust::sema) fn push_pat_shadow_none(&mut self, pat: &Pat, skip_name: &str) {
        match &pat.kind {
            PatKind::Ident { name, subpat, .. } => {
                if name != skip_name {
                    self.hint_env.push((name.clone(), None));
                }
                if let Some(sp) = subpat {
                    self.push_pat_shadow_none(sp, skip_name);
                }
            }
            PatKind::Tuple { elems, .. } => {
                for e in elems {
                    self.push_pat_shadow_none(e, skip_name);
                }
            }
            PatKind::TupleStruct(__ts) => {
                let TupleStructPat { elems, .. } = __ts.as_ref();
                for e in elems {
                    self.push_pat_shadow_none(e, skip_name);
                }
            }
            PatKind::Struct(__sp) => {
                let StructPat { fields, .. } = __sp.as_ref();
                for f in fields {
                    self.push_pat_shadow_none(&f.pat, skip_name);
                }
            }
            PatKind::Ref { inner, .. } => self.push_pat_shadow_none(inner, skip_name),
            PatKind::Slice(__sl) => {
                let SlicePat {
                    prefix,
                    rest,
                    suffix,
                } = __sl.as_ref();
                for p in prefix {
                    self.push_pat_shadow_none(p, skip_name);
                }
                if let Some(Some(rname)) = rest
                    && rname != skip_name
                {
                    self.hint_env.push((rname.clone(), None));
                }
                for s in suffix {
                    self.push_pat_shadow_none(s, skip_name);
                }
            }
            PatKind::Or(ps) => {
                if let Some(first) = ps.first() {
                    self.push_pat_shadow_none(first, skip_name);
                }
            }
            _ => {}
        }
    }

    pub(in crate::rust::sema) fn push_pat_hint_bindings(
        &mut self,
        pat: &Pat,
        sty: TypeId,
        skip_name: &str,
    ) {
        self.push_pat_hint_bindings_mode(pat, sty, skip_name, None);
    }

    fn push_pat_hint_bindings_mode(
        &mut self,
        pat: &Pat,
        sty: TypeId,
        skip_name: &str,
        ref_mode: Option<bool>,
    ) {
        let enter_ref = |mode: Option<bool>, is_mut: bool| -> Option<bool> {
            match (mode, is_mut) {
                (None, m) => Some(m),
                (Some(true), true) => Some(true),
                _ => Some(false),
            }
        };
        let mut cur_ty = sty;
        let mut cur_mode = ref_mode;
        let should_peel = !matches!(
            pat.kind,
            PatKind::Wildcard | PatKind::Ref { .. } | PatKind::Ident { subpat: None, .. }
        );
        if should_peel {
            while let TypeKind::Ref { mutable, inner } = self.sema.types.get(cur_ty).clone() {
                if self.sema.types.is_unsized(inner) {
                    break;
                }
                cur_mode = enter_ref(cur_mode, mutable);
                cur_ty = inner;
            }
        }
        match &pat.kind {
            PatKind::Ident {
                name,
                by_ref,
                is_mut,
                subpat,
            } => {
                let is_unit_variant_or_const = !*by_ref
                    && !*is_mut
                    && subpat.is_none()
                    && ({
                        let mut ety = cur_ty;
                        while let TypeKind::Ref { inner, .. } = *self.sema.types.get(ety) {
                            ety = inner;
                        }
                        matches!(
                            self.sema.types.get(ety),
                            TypeKind::Enum(et)
                                if et.variants.iter().any(|v| v.name == *name && v.fields.is_empty())
                        )
                    } || self
                        .sema
                        .resolve_const_path(core::slice::from_ref(name), self.mod_id, self.self_ty)
                        .is_some()
                        || self
                            .sema
                            .resolve_generic_enum_variant_path(
                                core::slice::from_ref(name),
                                self.mod_id,
                            )
                            .is_some());
                if !is_unit_variant_or_const && name != skip_name {
                    if cur_ty == TY_NEVER {
                        self.hint_env.push((name.clone(), None));
                        return;
                    }
                    let eff_by_ref = if *by_ref {
                        true
                    } else if *is_mut {
                        false
                    } else {
                        cur_mode.is_some()
                    };
                    let eff_ref_mut = if *by_ref {
                        *is_mut
                    } else {
                        cur_mode == Some(true)
                    };
                    let bty = if eff_by_ref {
                        self.sema.types.intern_ref(eff_ref_mut, cur_ty)
                    } else {
                        cur_ty
                    };
                    self.hint_env.push((name.clone(), Some(bty)));
                }
                if let Some(sp) = subpat {
                    self.push_pat_hint_bindings_mode(sp, cur_ty, skip_name, cur_mode);
                }
            }
            PatKind::Tuple { elems, .. } => {
                if let TypeKind::Tuple(ts) = self.sema.types.get(cur_ty).clone() {
                    for (p, t) in elems.iter().zip(ts.elems.iter()) {
                        self.push_pat_hint_bindings_mode(p, *t, skip_name, cur_mode);
                    }
                }
            }
            PatKind::TupleStruct(__ts) => {
                let TupleStructPat { path, elems, .. } = __ts.as_ref();
                match self.sema.types.get(cur_ty).clone() {
                    TypeKind::Enum(et) => {
                        if let Some(vname) = path.last()
                            && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                        {
                            for (p, fi) in elems.iter().zip(v.fields.iter()) {
                                self.push_pat_hint_bindings_mode(p, fi.ty, skip_name, cur_mode);
                            }
                        }
                    }
                    TypeKind::Struct(st) if st.is_tuple => {
                        for (p, fi) in elems.iter().zip(st.fields.iter()) {
                            self.push_pat_hint_bindings_mode(p, fi.ty, skip_name, cur_mode);
                        }
                    }
                    _ => {}
                }
            }
            PatKind::Struct(__sp) => {
                let StructPat { path, fields, .. } = __sp.as_ref();
                let field_list: Option<Vec<(String, TypeId)>> =
                    match self.sema.types.get(cur_ty).clone() {
                        TypeKind::Struct(st) => {
                            Some(st.fields.iter().map(|f| (f.name.clone(), f.ty)).collect())
                        }
                        TypeKind::Enum(et) => path.last().and_then(|vname| {
                            et.variants
                                .iter()
                                .find(|v| v.name == *vname)
                                .map(|v| v.fields.iter().map(|f| (f.name.clone(), f.ty)).collect())
                        }),
                        _ => None,
                    };
                if let Some(flist) = field_list {
                    for pf in fields {
                        if let Some((_, fty)) = flist.iter().find(|(fnm, _)| fnm == &pf.name) {
                            self.push_pat_hint_bindings_mode(&pf.pat, *fty, skip_name, cur_mode);
                        }
                    }
                }
            }
            PatKind::Slice(__sl) => {
                let SlicePat {
                    prefix,
                    rest,
                    suffix,
                } = __sl.as_ref();
                let elem_and_mode = match self.sema.types.get(cur_ty).clone() {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some((elem, cur_mode)),
                    TypeKind::Ref { mutable, inner } => match self.sema.types.get(inner).clone() {
                        TypeKind::Slice(elem) => Some((elem, enter_ref(cur_mode, mutable))),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some((elem, emode)) = elem_and_mode {
                    for p in prefix {
                        self.push_pat_hint_bindings_mode(p, elem, skip_name, emode);
                    }
                    for p in suffix {
                        self.push_pat_hint_bindings_mode(p, elem, skip_name, emode);
                    }
                    if let Some(Some(bname)) = rest
                        && bname != skip_name
                    {
                        let sl = self.sema.types.intern_slice(elem);
                        let rty = self.sema.types.intern_ref(emode == Some(true), sl);
                        self.hint_env.push((bname.clone(), Some(rty)));
                    }
                }
            }
            PatKind::Or(pats) => {
                if let Some(first) = pats.first() {
                    self.push_pat_hint_bindings_mode(first, sty, skip_name, ref_mode);
                }
            }
            PatKind::Ref { inner, .. } => {
                if let TypeKind::Ref { inner: it, .. } = self.sema.types.get(sty).clone() {
                    self.push_pat_hint_bindings_mode(inner, it, skip_name, None);
                }
            }
            _ => {}
        }
    }
}
