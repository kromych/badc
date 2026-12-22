//! Generic collection constructor fallbacks, concrete trait-impl specialization targets, and generic enum push-arg inference.

use super::*;

impl<'a> BodyChecker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_generic_collection_ctor_fallback(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        default_nums: bool,
        gid: GenericTypeId,
    ) -> Option<TypeId> {
        // Generic builder fallback: if `tail` is `name.finisher()` expecting `exp`, match
        // inherent methods on `gid` whose return type unifies with `exp` (e.g. `ArrayBuilder::take`).
        if let (Some(te), Some(exp)) = (tail, block_expected)
            && let ExprKind::MethodCall(__mc) = &te.kind
            && let MethodCallExpr {
                receiver,
                method,
                args,
                ..
            } = __mc.as_ref()
            && args.is_empty()
            && is_var_path(receiver, name)
        {
            self.sema.sync_generic_impl_index();
            let cand_gis = self
                .sema
                .generic_impls_by_gid
                .get(&gid)
                .cloned()
                .unwrap_or_default();
            for idx in cand_gis {
                let imp_mod = self.sema.generic_impls[idx].mod_id;
                let fdecl_opt = self.sema.generic_impls[idx]
                    .block
                    .items
                    .iter()
                    .find_map(|it| match &it.kind {
                        ItemKind::Fn(f)
                            if f.name == *method
                                && f.generics.is_empty()
                                && f.params.len() == 1
                                && matches!(f.params.first(), Some(FnParam::SelfParam { .. })) =>
                        {
                            Some(f.ret.clone())
                        }
                        _ => None,
                    });
                let Some(Some(ret_te)) = fdecl_opt else {
                    continue;
                };
                let imp_gens = self.sema.generic_impls[idx].block.generics.clone();
                let imp_target = self.sema.generic_impls[idx].block.target.clone();
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                self.sema.unify_type_expr(
                    &ret_te,
                    exp,
                    &imp_gens,
                    &mut inf_types,
                    &mut inf_consts,
                    imp_mod,
                    None,
                );
                if let Some(recv_ty) = self.try_resolve_under(
                    &imp_target,
                    imp_mod,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                ) {
                    return Some(recv_ty);
                }
            }
        }
        // Generic fallback for any 1-type-parameter container/wrapper (e.g. `Attr::none`,
        // `VecAttr::none`, `OnceCell::new` + `get_or_init`): inspect inherent methods whose
        // parameter has type `T`, `Option<T>`, or `F: FnOnce() -> T` / `Result<T, _>`.
        if self.sema.generic_types[gid.0 as usize].generics.len() == 1
            && matches!(
                self.sema.generic_types[gid.0 as usize].generics[0],
                GenericParam::Type(_)
            )
        {
            #[derive(Copy, Clone)]
            enum ArgExtract {
                Direct,
                OptionInner,
                FnRet,
                FnRetResultOk,
            }
            struct FnParamSpec {
                mname: String,
                arity: usize,
                arg_idx: usize,
                fixed_idx: usize,
                fixed_te: TypeExpr,
                imp_mod: usize,
                t_idx: usize,
                t_is_ref: bool,
            }
            let mut method_specs: Vec<(String, usize, usize, ArgExtract)> = Vec::new();
            let mut fn_param_specs: Vec<FnParamSpec> = Vec::new();
            self.sema.sync_generic_impl_index();
            let cand_gis = self
                .sema
                .generic_impls_by_gid
                .get(&gid)
                .cloned()
                .unwrap_or_default();
            for idx in cand_gis {
                let imp = &self.sema.generic_impls[idx];
                if imp.block.generics.len() != 1 {
                    continue;
                }
                let GenericParam::Type(__tp) = &imp.block.generics[0] else {
                    continue;
                };
                let TypeGenericParam { name: tname, .. } = __tp.as_ref();
                for it in &imp.block.items {
                    if let ItemKind::Fn(f) = &it.kind
                        && matches!(f.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let arity = f.params.len() - 1;
                        for (arg_idx, p) in f.params.iter().skip(1).enumerate() {
                            if let FnParam::Typed { ty, .. } = p {
                                match &ty.kind {
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1
                                        && pargs.is_empty()
                                        && psegs[0] == *tname =>
                                    {
                                        method_specs.push((
                                            f.name.clone(),
                                            arity,
                                            arg_idx,
                                            ArgExtract::Direct,
                                        ));
                                    }
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1 && pargs.is_empty() => {
                                        if let Some(fb) =
                                            f.generics.iter().find_map(|gp| match gp {
                                                GenericParam::Type(__tp)
                                                    if let TypeGenericParam {
                                                        name: fn_p,
                                                        fn_bound: Some(fb),
                                                        ..
                                                    } = __tp.as_ref()
                                                        && fn_p == &psegs[0] =>
                                                {
                                                    Some(fb)
                                                }
                                                _ => None,
                                            })
                                        {
                                            if let Some(ret_te) = fb.ret.as_deref() {
                                                match &ret_te.kind {
                                                    TypeExprKind::Path {
                                                        segs: rsegs,
                                                        args: rargs,
                                                    } if rsegs.len() == 1
                                                        && rargs.is_empty()
                                                        && rsegs[0] == *tname =>
                                                    {
                                                        method_specs.push((
                                                            f.name.clone(),
                                                            arity,
                                                            arg_idx,
                                                            ArgExtract::FnRet,
                                                        ));
                                                    }
                                                    TypeExprKind::Path {
                                                        segs: rsegs,
                                                        args: rargs,
                                                    } if rsegs.last().map(String::as_str)
                                                        == Some("Result")
                                                        && !rargs.is_empty()
                                                        && matches!(
                                                            &rargs[0],
                                                            GenericArg::Type(TypeExpr {
                                                                kind: TypeExprKind::Path { segs: isegs, args: iargs },
                                                                ..
                                                            }) if isegs.len() == 1 && iargs.is_empty() && isegs[0] == *tname
                                                        ) =>
                                                    {
                                                        method_specs.push((
                                                            f.name.clone(),
                                                            arity,
                                                            arg_idx,
                                                            ArgExtract::FnRetResultOk,
                                                        ));
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            if fb.params.len() == 2 {
                                                let match_t = |te: &TypeExpr| -> Option<bool> {
                                                    match &te.kind {
                                                        TypeExprKind::Ref { inner, .. } => {
                                                            matches!(&inner.kind, TypeExprKind::Path { segs: s, args: a } if s.len() == 1 && a.is_empty() && s[0] == *tname).then_some(true)
                                                        }
                                                        TypeExprKind::Path { segs: s, args: a }
                                                            if s.len() == 1
                                                                && a.is_empty()
                                                                && s[0] == *tname =>
                                                        {
                                                            Some(false)
                                                        }
                                                        _ => None,
                                                    }
                                                };
                                                if let Some(is_ref) = match_t(&fb.params[1])
                                                    && !type_expr_has_infer(&fb.params[0])
                                                {
                                                    fn_param_specs.push(FnParamSpec {
                                                        mname: f.name.clone(),
                                                        arity,
                                                        arg_idx,
                                                        fixed_idx: 0,
                                                        fixed_te: fb.params[0].clone(),
                                                        imp_mod: imp.mod_id,
                                                        t_idx: 1,
                                                        t_is_ref: is_ref,
                                                    });
                                                } else if let Some(is_ref) = match_t(&fb.params[0])
                                                    && !type_expr_has_infer(&fb.params[1])
                                                {
                                                    fn_param_specs.push(FnParamSpec {
                                                        mname: f.name.clone(),
                                                        arity,
                                                        arg_idx,
                                                        fixed_idx: 1,
                                                        fixed_te: fb.params[1].clone(),
                                                        imp_mod: imp.mod_id,
                                                        t_idx: 0,
                                                        t_is_ref: is_ref,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.last().map(String::as_str) == Some("Option")
                                        && pargs.len() == 1
                                        && matches!(
                                            &pargs[0],
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs: isegs, args: iargs },
                                                ..
                                            }) if isegs.len() == 1 && iargs.is_empty() && isegs[0] == *tname
                                        ) =>
                                    {
                                        method_specs.push((
                                            f.name.clone(),
                                            arity,
                                            arg_idx,
                                            ArgExtract::OptionInner,
                                        ));
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            for FnParamSpec {
                mname,
                arity,
                arg_idx,
                fixed_idx,
                fixed_te,
                imp_mod,
                t_idx,
                t_is_ref,
            } in fn_param_specs
            {
                let Ok(fixed_ty) = self.sema.resolve_type(&fixed_te, imp_mod, None) else {
                    continue;
                };
                for st in rem_stmts {
                    let StmtKind::Expr { expr, .. } = &st.kind else {
                        continue;
                    };
                    if let ExprKind::MethodCall(__mc) = &expr.kind
                        && let MethodCallExpr {
                            receiver,
                            method,
                            args,
                            ..
                        } = __mc.as_ref()
                        && is_var_path(receiver, name)
                        && *method == mname
                        && args.len() == arity
                        && let ExprKind::Closure { params, body, .. } = &args[arg_idx].kind
                        && params.len() == 2
                        && let PatKind::Ident {
                            name: t_pname,
                            subpat: None,
                            ..
                        } = &params[t_idx].pat.kind
                    {
                        let mark = self.hint_env.len();
                        self.push_pat_hint_bindings(&params[fixed_idx].pat, fixed_ty, t_pname);
                        let raw = self.scan_expr_for_var_hint(t_pname, body);
                        self.hint_env.truncate(mark);
                        if let Some(rt) = raw {
                            let elem_t = if t_is_ref {
                                self.sema.types.deref_inner(rt).unwrap_or(rt)
                            } else {
                                rt
                            };
                            if !self.sema.types.is_unsized(elem_t)
                                && let Ok(inst) = self.sema.instantiate_generic_type_mono(
                                    gid,
                                    vec![MonoArg::Type(elem_t)],
                                    init.span,
                                )
                            {
                                return Some(inst);
                            }
                        }
                    }
                }
            }
            for (mname, arity, arg_idx, extract) in method_specs {
                if let Some(mut t) = self.scan_stmts_for_single_method_arg(
                    name,
                    &mname,
                    arity,
                    arg_idx,
                    rem_stmts,
                    tail,
                    default_nums,
                ) {
                    match extract {
                        ArgExtract::Direct => {}
                        ArgExtract::OptionInner => {
                            let Some(inner) = (match self.sema.types.get(t) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            }) else {
                                continue;
                            };
                            t = inner;
                        }
                        ArgExtract::FnRet => {
                            let TypeKind::FnPtr(fp) = self.sema.types.get(t) else {
                                continue;
                            };
                            if fp.ret == TY_NEVER {
                                continue;
                            }
                            t = fp.ret;
                        }
                        ArgExtract::FnRetResultOk => {
                            let TypeKind::FnPtr(fp) = self.sema.types.get(t) else {
                                continue;
                            };
                            if fp.ret == TY_NEVER {
                                continue;
                            }
                            let Some(ok_ty) = (match self.sema.types.get(fp.ret) {
                                TypeKind::Enum(et) => et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty),
                                _ => None,
                            }) else {
                                continue;
                            };
                            t = ok_ty;
                        }
                    }
                    if self.sema.types.is_unsized(t) {
                        continue;
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(t)], init.span)
                        .ok();
                }
            }
            // Method return -> `if let Enum::Variant(v) = out { return Err(v); }` or local hint
            // (e.g. `let mut fulfill_cx = FulfillmentCtxt::new(at.infcx); let errors = fulfill_cx.try_evaluate_obligations(...); if let TraitErrors::HasErrors(errors) = errors { return Err(errors); }`).
            for (ri, rst) in rem_stmts.iter().enumerate() {
                if let StmtKind::Let(__ls) = &rst.kind
                    && let LetStmt {
                        pat: rpat,
                        init:
                            Some(Expr {
                                kind: ExprKind::MethodCall(__mc),
                                ..
                            }),
                        ..
                    } = __ls.as_ref()
                    && let MethodCallExpr {
                        receiver: rrecv,
                        method: rmeth,
                        ..
                    } = __mc.as_ref()
                    && is_var_path(rrecv, name)
                    && let PatKind::Ident {
                        name: out_var,
                        subpat: None,
                        ..
                    } = &rpat.kind
                {
                    let post = &rem_stmts[ri + 1..];
                    let mut out_ty = self.infer_local_hint(out_var, post, tail, block_expected);
                    if out_ty.is_none() {
                        for pst in post {
                            if let StmtKind::Expr {
                                expr:
                                    Expr {
                                        kind: ExprKind::IfLet(__il),
                                        ..
                                    },
                                ..
                            } = &pst.kind
                                && let IfLetExpr {
                                    pat: ilpat,
                                    scrutinee,
                                    then_blk,
                                    ..
                                } = __il.as_ref()
                                && is_var_path(scrutinee, out_var)
                                && let PatKind::TupleStruct(__ts) = &ilpat.kind
                                && let TupleStructPat {
                                    path: vpath,
                                    elems: velems,
                                    ..
                                } = __ts.as_ref()
                                && let Some((egid, vidx)) = self
                                    .sema
                                    .resolve_generic_enum_variant_path(vpath, self.mod_id)
                            {
                                let tpl = self.sema.generic_types[egid.0 as usize].clone();
                                if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) =
                                    &tpl.kind
                                    && let Some(vdecl) = ed.variants.get(vidx)
                                    && let StructKind::Tuple(tfs) = &vdecl.kind
                                    && tfs.len() == velems.len()
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    for (vf, ve) in tfs.iter().zip(velems.iter()) {
                                        if let PatKind::Ident {
                                            name: vn,
                                            subpat: None,
                                            ..
                                        } = &ve.kind
                                            && let Some(vt) = self.infer_local_hint(
                                                vn,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                                None,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                &vf.ty,
                                                vt,
                                                &tpl.generics,
                                                &mut inf_t,
                                                &mut inf_c,
                                                tpl.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                    let mut margs = Vec::with_capacity(tpl.generics.len());
                                    let mut all_bound = true;
                                    for gp in &tpl.generics {
                                        match gp {
                                            GenericParam::Type(__tp) => {
                                                let TypeGenericParam { name: gn, .. } =
                                                    __tp.as_ref();
                                                if let Some(&ty) = inf_t.get(gn) {
                                                    margs.push(MonoArg::Type(ty));
                                                } else {
                                                    all_bound = false;
                                                    break;
                                                }
                                            }
                                            GenericParam::Const(__cp) => {
                                                let ConstGenericParam { name: gn, .. } =
                                                    __cp.as_ref();
                                                if let Some(&(v, _)) = inf_c.get(gn) {
                                                    margs.push(MonoArg::Const(v));
                                                } else {
                                                    all_bound = false;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if all_bound
                                        && let Ok(ety) = self
                                            .sema
                                            .instantiate_generic_type_mono(egid, margs, init.span)
                                    {
                                        out_ty = Some(ety);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(oty) = out_ty
                        && !self.sema.types.is_unsized(oty)
                    {
                        // Search generic inherent impls and trait impls on `gid` for `rmeth`.
                        let cand_gis2 = self
                            .sema
                            .generic_impls_by_gid
                            .get(&gid)
                            .cloned()
                            .unwrap_or_default();
                        for idx in cand_gis2 {
                            let imp_block = self.sema.generic_impls[idx].block.clone();
                            let imp_mod = self.sema.generic_impls[idx].mod_id;
                            for it in &imp_block.items {
                                if let ItemKind::Fn(f) = &it.kind
                                    && f.name == *rmeth
                                    && let Some(ret_te) = &f.ret
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    self.sema.unify_type_expr(
                                        ret_te,
                                        oty,
                                        &imp_block.generics,
                                        &mut inf_t,
                                        &mut inf_c,
                                        imp_mod,
                                        None,
                                    );
                                    if let Some(target_ty) = self.try_resolve_under(
                                        &imp_block.target,
                                        imp_mod,
                                        None,
                                        None,
                                        &inf_t,
                                        &inf_c,
                                    ) && self
                                        .sema
                                        .mono_type_origin
                                        .get(&target_ty)
                                        .is_some_and(|(og, _)| *og == gid)
                                    {
                                        return Some(target_ty);
                                    }
                                }
                            }
                        }
                        let is_builtin_vec_m = Some(gid) == self.sema.core_vec_gid()
                            && matches!(
                                rmeth.as_str(),
                                "len"
                                    | "is_empty"
                                    | "capacity"
                                    | "clear"
                                    | "first"
                                    | "last"
                                    | "get"
                                    | "get_mut"
                                    | "iter"
                                    | "iter_mut"
                                    | "as_slice"
                                    | "as_mut_slice"
                                    | "as_ptr"
                                    | "as_mut_ptr"
                            );
                        let has_inherent_m = is_builtin_vec_m
                            || self
                                .sema
                                .find_generic_impl_for_type_template(gid, rmeth)
                                .is_some();
                        if !has_inherent_m {
                            self.sema.sync_trait_impl_index();
                            let cand_tis = self
                                .sema
                                .trait_impl_by_generic_target
                                .get(&(gid, rmeth.clone()))
                                .cloned()
                                .unwrap_or_default();
                            for idx in cand_tis {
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
                                if self.sema.trait_impls[idx].block.generics.is_empty() {
                                    continue;
                                }
                                let has_m =
                                    self.sema.trait_impls[idx].block.items.iter().any(|it| {
                                        matches!(&it.kind, ItemKind::Fn(f) if f.name == *rmeth && f.ret.is_some())
                                    });
                                if !has_m {
                                    continue;
                                }
                                let imp_block = self.sema.trait_impls[idx].block.clone();
                                for it in &imp_block.items {
                                    if let ItemKind::Fn(f) = &it.kind
                                        && f.name == *rmeth
                                        && let Some(ret_te) = &f.ret
                                    {
                                        let mut inf_t = BTreeMap::new();
                                        let mut inf_c = BTreeMap::new();
                                        self.sema.unify_type_expr(
                                            ret_te,
                                            oty,
                                            &imp_block.generics,
                                            &mut inf_t,
                                            &mut inf_c,
                                            imp_mod,
                                            None,
                                        );
                                        if (!inf_t.is_empty() || !inf_c.is_empty())
                                            && let Some(target_ty) = self.try_resolve_under(
                                                &imp_block.target,
                                                imp_mod,
                                                None,
                                                None,
                                                &inf_t,
                                                &inf_c,
                                            )
                                            && self
                                                .sema
                                                .mono_type_origin
                                                .get(&target_ty)
                                                .is_some_and(|(og, _)| *og == gid)
                                        {
                                            return Some(target_ty);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // Concrete trait-impl specialization fallback: if `name.m(...)` calls a trait method
        // implemented only for a single concrete specialization of `gid` (e.g. `impl BufMut for Vec<u8>`
        // or `impl io::Write for Vec<u8>`), infer that specialization directly.
        if let Some(spec_ty) = self.infer_unique_concrete_trait_target(name, gid, rem_stmts, tail) {
            return Some(spec_ty);
        }
        None
    }

    fn infer_unique_concrete_trait_target(
        &mut self,
        var: &str,
        gid: GenericTypeId,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        fn collect_expr(var: &str, e: &Expr, out: &mut Vec<String>) {
            match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_var_path(receiver, var) && !out.contains(method) {
                        out.push(method.clone());
                    }
                    collect_expr(var, receiver, out);
                    for a in args {
                        collect_expr(var, a, out);
                    }
                }
                ExprKind::Call { callee, args } => {
                    collect_expr(var, callee, out);
                    for a in args {
                        collect_expr(var, a, out);
                    }
                }
                ExprKind::Unary { expr, .. }
                | ExprKind::Cast { expr, .. }
                | ExprKind::Try(expr)
                | ExprKind::Field { base: expr, .. } => collect_expr(var, expr, out),
                ExprKind::Binary { lhs, rhs, .. }
                | ExprKind::Assign { lhs, rhs }
                | ExprKind::CompoundAssign { lhs, rhs, .. }
                | ExprKind::Index {
                    base: lhs,
                    index: rhs,
                } => {
                    collect_expr(var, lhs, out);
                    collect_expr(var, rhs, out);
                }
                ExprKind::AssertEq(__aq) => {
                    let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                    collect_expr(var, lhs, out);
                    collect_expr(var, rhs, out);
                }
                ExprKind::Block { block, .. } => {
                    collect_stmts(var, &block.stmts, block.tail.as_deref(), out);
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_expr(var, cond, out);
                    collect_stmts(var, &then_blk.stmts, then_blk.tail.as_deref(), out);
                    if let Some(ee) = else_expr {
                        collect_expr(var, ee, out);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    collect_expr(var, scrutinee, out);
                    collect_stmts(var, &then_blk.stmts, then_blk.tail.as_deref(), out);
                    if let Some(ee) = else_expr {
                        collect_expr(var, ee, out);
                    }
                }
                ExprKind::Loop { body, .. } => {
                    collect_stmts(var, &body.stmts, body.tail.as_deref(), out);
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { cond, body, .. } = __wh.as_ref();
                    collect_expr(var, cond, out);
                    collect_stmts(var, &body.stmts, body.tail.as_deref(), out);
                }
                ExprKind::For(__fe) => {
                    let ForExpr { iter, body, .. } = __fe.as_ref();
                    collect_expr(var, iter, out);
                    collect_stmts(var, &body.stmts, body.tail.as_deref(), out);
                }
                ExprKind::Match { scrutinee, arms } => {
                    collect_expr(var, scrutinee, out);
                    for a in arms {
                        if let Some(g) = &a.guard {
                            collect_expr(var, g, out);
                        }
                        collect_expr(var, &a.body, out);
                    }
                }
                ExprKind::Tuple(es) | ExprKind::Array(es) => {
                    for x in es {
                        collect_expr(var, x, out);
                    }
                }
                ExprKind::Closure { body, .. } => collect_expr(var, body, out),
                _ => {}
            }
        }
        fn collect_stmts(var: &str, stmts: &[Stmt], tail: Option<&Expr>, out: &mut Vec<String>) {
            for st in stmts {
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt { pat, init, .. } = __ls.as_ref();
                        if let Some(ie) = init {
                            collect_expr(var, ie, out);
                        }
                        if pat_binds_name(pat, var) {
                            return;
                        }
                    }
                    StmtKind::Expr { expr, .. } => collect_expr(var, expr, out),
                    _ => {}
                }
            }
            if let Some(te) = tail {
                collect_expr(var, te, out);
            }
        }
        let mut called = Vec::new();
        collect_stmts(var, stmts, tail, &mut called);
        for mname in &called {
            if let Some(rt) = self.find_unique_concrete_trait_target_for_method(gid, mname, None) {
                return Some(rt);
            }
        }
        None
    }

    pub(in super::super) fn find_unique_concrete_trait_target_for_method(
        &mut self,
        gid: GenericTypeId,
        mname: &str,
        required_trait: Option<TraitId>,
    ) -> Option<TypeId> {
        let eff_gid = self.sema.unwrap_generic_type_alias(gid);
        if required_trait.is_none()
            && (matches!(
                self.sema.generic_types[eff_gid.0 as usize].name.as_str(),
                "Arc" | "Rc" | "Box" | "Pin" | "Weak"
            ) || self
                .sema
                .find_generic_impl_for_type_template(gid, mname)
                .is_some()
                || (eff_gid != gid
                    && self
                        .sema
                        .find_generic_impl_for_type_template(eff_gid, mname)
                        .is_some())
                || (Some(eff_gid) == self.sema.core_vec_gid()
                    && matches!(
                        mname,
                        "len"
                            | "is_empty"
                            | "capacity"
                            | "clear"
                            | "first"
                            | "last"
                            | "get"
                            | "get_mut"
                            | "iter"
                            | "iter_mut"
                            | "as_slice"
                            | "as_mut_slice"
                            | "as_ptr"
                            | "as_mut_ptr"
                    )))
        {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs: Vec<usize> = if let Some(req_tid) = required_trait {
            self.sema
                .trait_impls_by_trait
                .get(&req_tid)
                .cloned()
                .unwrap_or_default()
        } else {
            let mut v = self
                .sema
                .trait_impl_by_generic_target
                .get(&(eff_gid, String::from(mname)))
                .cloned()
                .unwrap_or_default();
            if eff_gid != gid
                && let Some(v2) = self
                    .sema
                    .trait_impl_by_generic_target
                    .get(&(gid, String::from(mname)))
            {
                v.extend_from_slice(v2);
            }
            if let Some((b0, _, _)) = self.sema.trait_impl_method_index.get(mname) {
                v.extend_from_slice(b0);
            }
            v
        };
        let mut unique_target: Option<TypeId> = None;
        let mut ambiguous = false;
        let mut has_generic_for_gid = false;
        for idx in cand_idxs {
            if let Some(req_tid) = required_trait {
                if self.sema.trait_impls[idx].trait_id != Some(req_tid) {
                    continue;
                }
            } else {
                let in_scope = self.sema.trait_impls[idx].trait_id.is_some_and(|tid| {
                    self.sema.modules[self.mod_id]
                        .traits
                        .values()
                        .any(|&t| t == tid)
                        || self.sema.traits[tid.0 as usize].mod_id == self.mod_id
                        || self
                            .sema
                            .core_mod_id
                            .is_some_and(|cm| self.sema.traits[tid.0 as usize].mod_id == cm)
                        || self
                            .impl_trait_id
                            .is_some_and(|itid| self.sema.collect_supertraits(itid).contains(&tid))
                });
                if !in_scope
                    || !self
                        .sema
                        .trait_impl_has_method(&self.sema.trait_impls[idx], mname)
                {
                    continue;
                }
            }
            let imp_resolved = if let Some(rt) = self.sema.trait_impls[idx].resolved_target {
                Some(rt)
            } else if self.sema.trait_impls[idx].block.generics.is_empty() {
                let target_te = self.sema.trait_impls[idx].block.target.clone();
                let imp_mod = self.sema.trait_impls[idx].mod_id;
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
            if let Some(rt) = imp_resolved {
                if self
                    .sema
                    .mono_type_origin
                    .get(&rt)
                    .is_some_and(|(og, _)| *og == gid)
                {
                    if unique_target.is_none() {
                        unique_target = Some(rt);
                    } else if unique_target != Some(rt) {
                        ambiguous = true;
                    }
                }
            } else {
                let imp_mod = self.sema.trait_impls[idx].mod_id;
                if let TypeExprKind::Path { segs, .. } =
                    &self.sema.trait_impls[idx].block.target.kind
                    && self.sema.resolve_generic_type_path(segs, imp_mod) == Some(gid)
                {
                    has_generic_for_gid = true;
                    break;
                }
            }
        }
        if !has_generic_for_gid && !ambiguous {
            unique_target
        } else {
            None
        }
    }

    /// Resolve a unique concrete specialization of `gid` implementing `required_trait`,
    /// walking one level of blanket `impl<T: SuperTrait> Trait for T` (e.g.
    /// `ciborium_io::Write` -> `std::io::Write` -> `Vec<u8>`).
    pub(in super::super) fn find_unique_concrete_trait_target_for_bound(
        &mut self,
        gid: GenericTypeId,
        required_trait: TraitId,
        depth: usize,
    ) -> Option<TypeId> {
        if let Some(t) =
            self.find_unique_concrete_trait_target_for_method(gid, "", Some(required_trait))
        {
            return Some(t);
        }
        if depth >= 2 {
            return None;
        }
        self.sema.sync_trait_impl_index();
        let cand_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&required_trait)
            .cloned()
            .unwrap_or_default();
        let mut unique_super: Option<TraitId> = None;
        for idx in cand_idxs {
            let imp = &self.sema.trait_impls[idx];
            if imp.trait_id != Some(required_trait) || imp.resolved_target.is_some() {
                continue;
            }
            let TypeExprKind::Path { segs, args } = &imp.block.target.kind else {
                continue;
            };
            if segs.len() != 1 || !args.is_empty() {
                continue;
            }
            let Some(GenericParam::Type(__tp)) = imp
                .block
                .generics
                .iter()
                .find(|gp| matches!(gp, GenericParam::Type(__tp2) if { let TypeGenericParam { name, .. } = __tp2.as_ref(); name == &segs[0] }))
            else {
                continue;
            };
            let TypeGenericParam {
                trait_bounds,
                trait_bound_args,
                ..
            } = __tp.as_ref();
            let imp_mod = imp.mod_id;
            let bpaths: Vec<Vec<String>> = trait_bounds
                .iter()
                .cloned()
                .chain(
                    trait_bound_args
                        .iter()
                        .filter(|(_, ta)| ta.is_empty())
                        .map(|(tp, _)| tp.clone()),
                )
                .collect();
            for bp in &bpaths {
                if let Some(stid) = self.sema.resolve_trait_path(bp, imp_mod)
                    && !self.sema.traits[stid.0 as usize].decl.is_auto
                    && stid != required_trait
                {
                    if unique_super.is_some_and(|prev| prev != stid) {
                        return None;
                    }
                    unique_super = Some(stid);
                }
            }
        }
        let stid = unique_super?;
        self.find_unique_concrete_trait_target_for_bound(gid, stid, depth + 1)
    }

    pub(in super::super) fn find_unique_concrete_trait_target_with_args(
        &mut self,
        gid: GenericTypeId,
        required_trait: TraitId,
        trait_arg_tys: &[TypeId],
    ) -> Option<TypeId> {
        self.sema.sync_trait_impl_index();
        let cand_idxs = self
            .sema
            .trait_impls_by_trait
            .get(&required_trait)
            .cloned()
            .unwrap_or_default();
        let mut unique_target: Option<TypeId> = None;
        let mut ambiguous = false;
        let mut has_generic_for_gid = false;
        for idx in cand_idxs {
            if self.sema.trait_impls[idx].trait_id != Some(required_trait) {
                continue;
            }
            let imp_resolved = if let Some(rt) = self.sema.trait_impls[idx].resolved_target {
                Some(rt)
            } else if self.sema.trait_impls[idx].block.generics.is_empty() {
                let target_te = self.sema.trait_impls[idx].block.target.clone();
                let imp_mod = self.sema.trait_impls[idx].mod_id;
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
            if let Some(rt) = imp_resolved {
                if !self
                    .sema
                    .mono_type_origin
                    .get(&rt)
                    .is_some_and(|(og, _)| *og == gid)
                {
                    continue;
                }
                if !trait_arg_tys.is_empty() {
                    let imp_mod = self.sema.trait_impls[idx].mod_id;
                    let targs: Vec<GenericArg> = self.sema.trait_impls[idx]
                        .block
                        .trait_path
                        .as_ref()
                        .map(|(_, a)| a.clone())
                        .unwrap_or_default();
                    let saved = core::mem::take(&mut self.sema.subst_stack);
                    let mut imp_arg_tys = Vec::new();
                    let mut ok = true;
                    for ga in &targs {
                        if let GenericArg::Type(te) = ga {
                            if let Ok(aty) = self.sema.resolve_type(te, imp_mod, Some(rt)) {
                                imp_arg_tys.push(aty);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    self.sema.subst_stack = saved;
                    if !ok || imp_arg_tys != trait_arg_tys {
                        continue;
                    }
                }
                if unique_target.is_none() {
                    unique_target = Some(rt);
                } else if unique_target != Some(rt) {
                    ambiguous = true;
                }
            } else {
                let imp_mod = self.sema.trait_impls[idx].mod_id;
                let block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                if let TypeExprKind::Path { segs, .. } = &block.target.kind
                    && self.sema.resolve_generic_type_path(segs, imp_mod) == Some(gid)
                {
                    let mut resolved_from_targs = None;
                    if !trait_arg_tys.is_empty()
                        && let Some((_, imp_targs)) = &block.trait_path
                    {
                        let imp_ty_args: Vec<&TypeExpr> = imp_targs
                            .iter()
                            .filter_map(|ga| match ga {
                                GenericArg::Type(te) => Some(te),
                                _ => None,
                            })
                            .collect();
                        if imp_ty_args.len() >= trait_arg_tys.len() {
                            let mut inf_t = BTreeMap::new();
                            let mut inf_c = BTreeMap::new();
                            let saved = core::mem::take(&mut self.sema.subst_stack);
                            for (ite, &aty) in imp_ty_args.iter().zip(trait_arg_tys.iter()) {
                                self.sema.unify_type_expr(
                                    ite,
                                    aty,
                                    &block.generics,
                                    &mut inf_t,
                                    &mut inf_c,
                                    imp_mod,
                                    None,
                                );
                            }
                            let sub = SubstEnv {
                                types: inf_t,
                                consts: inf_c,
                                ..Default::default()
                            };
                            self.sema.subst_stack.push(sub);
                            let target_res = self.sema.resolve_type(&block.target, imp_mod, None);
                            self.sema.subst_stack = saved;
                            if let Ok(rt) = target_res
                                && self
                                    .sema
                                    .mono_type_origin
                                    .get(&rt)
                                    .is_some_and(|(og, _)| *og == gid)
                            {
                                resolved_from_targs = Some(rt);
                            }
                        }
                    }
                    if let Some(rt) = resolved_from_targs {
                        if unique_target.is_none() {
                            unique_target = Some(rt);
                        } else if unique_target != Some(rt) {
                            ambiguous = true;
                        }
                    } else {
                        has_generic_for_gid = true;
                        break;
                    }
                }
            }
        }
        if !has_generic_for_gid && !ambiguous {
            unique_target
        } else {
            None
        }
    }

    pub(in super::super) fn infer_generic_enum_from_push_args(
        &mut self,
        var: &str,
        methods: &[&str],
        stmts: &[Stmt],
        default_nums: bool,
        span: Span,
    ) -> Option<TypeId> {
        let mut target_gid: Option<GenericTypeId> = None;
        let mut conflict = false;
        let mut inf_types: BTreeMap<String, TypeId> = BTreeMap::new();
        let mut inf_consts: BTreeMap<String, (i128, TypeId)> = BTreeMap::new();
        self.collect_generic_enum_push_args_stmts(
            var,
            methods,
            stmts,
            None,
            default_nums,
            &mut target_gid,
            &mut conflict,
            &mut inf_types,
            &mut inf_consts,
        );
        if conflict {
            return None;
        }
        let egid = target_gid?;
        let tpl = self.sema.generic_types[egid.0 as usize].clone();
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

    #[allow(clippy::too_many_arguments)]
    fn collect_generic_enum_push_args_stmts(
        &mut self,
        var: &str,
        methods: &[&str],
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
        target_gid: &mut Option<GenericTypeId>,
        conflict: &mut bool,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        let mark = self.hint_env.len();
        for (si, st) in stmts.iter().enumerate() {
            if *conflict {
                break;
            }
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        expr,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
                StmtKind::Let(__ls) => {
                    let LetStmt {
                        pat,
                        ty,
                        init,
                        else_blk,
                        ..
                    } = __ls.as_ref();
                    if let Some(ie) = init {
                        if let PatKind::Ident {
                            name: cname,
                            subpat: None,
                            ..
                        } = &pat.kind
                            && let ExprKind::Closure {
                                params: cparams,
                                body: cbody,
                                ..
                            } = &ie.kind
                            && !cparams.iter().any(|cp| pat_binds_name(&cp.pat, var))
                        {
                            fn find_call_args<'a>(
                                cname: &str,
                                arity: usize,
                                stmts: &'a [Stmt],
                                tail: Option<&'a Expr>,
                            ) -> Option<&'a [Expr]> {
                                fn in_expr<'a>(
                                    cname: &str,
                                    arity: usize,
                                    e: &'a Expr,
                                ) -> Option<&'a [Expr]> {
                                    match &e.kind {
                                        ExprKind::Call { callee, args }
                                            if args.len() == arity
                                                && is_var_path(callee, cname) =>
                                        {
                                            Some(args.as_slice())
                                        }
                                        ExprKind::Call { callee, args } => {
                                            in_expr(cname, arity, callee).or_else(|| {
                                                args.iter().find_map(|a| in_expr(cname, arity, a))
                                            })
                                        }
                                        ExprKind::Block { block, .. }
                                        | ExprKind::Loop { body: block, .. } => find_call_args(
                                            cname,
                                            arity,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        ),
                                        ExprKind::If {
                                            cond,
                                            then_blk,
                                            else_expr,
                                        } => in_expr(cname, arity, cond)
                                            .or_else(|| {
                                                find_call_args(
                                                    cname,
                                                    arity,
                                                    &then_blk.stmts,
                                                    then_blk.tail.as_deref(),
                                                )
                                            })
                                            .or_else(|| {
                                                else_expr
                                                    .as_deref()
                                                    .and_then(|ee| in_expr(cname, arity, ee))
                                            }),
                                        _ => None,
                                    }
                                }
                                for s in stmts {
                                    match &s.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(a) = in_expr(cname, arity, expr) {
                                                return Some(a);
                                            }
                                        }
                                        StmtKind::Let(__ls)
                                            if let LetStmt { init: Some(e), .. } =
                                                __ls.as_ref() =>
                                        {
                                            if let Some(a) = in_expr(cname, arity, e) {
                                                return Some(a);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                tail.and_then(|t| in_expr(cname, arity, t))
                            }
                            let cmark = self.hint_env.len();
                            let call_args_opt =
                                find_call_args(cname, cparams.len(), &stmts[si + 1..], tail);
                            for (pi, cp) in cparams.iter().enumerate() {
                                let pty = cp
                                    .ty
                                    .as_ref()
                                    .filter(|te| !type_expr_has_infer(te))
                                    .and_then(|te| {
                                        self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                                    })
                                    .or_else(|| {
                                        call_args_opt.and_then(|ca| {
                                            self.quick_infer_expr_ty_ex(&ca[pi], default_nums)
                                        })
                                    });
                                if let Some(pt) = pty {
                                    self.push_pat_hint_bindings(&cp.pat, pt, var);
                                }
                            }
                            self.collect_generic_enum_push_args_expr(
                                var,
                                methods,
                                cbody,
                                default_nums,
                                target_gid,
                                conflict,
                                inf_types,
                                inf_consts,
                            );
                            self.hint_env.truncate(cmark);
                        } else {
                            self.collect_generic_enum_push_args_expr(
                                var,
                                methods,
                                ie,
                                default_nums,
                                target_gid,
                                conflict,
                                inf_types,
                                inf_consts,
                            );
                        }
                    }
                    if let Some(eb) = else_blk {
                        self.collect_generic_enum_push_args_stmts(
                            var,
                            methods,
                            &eb.stmts,
                            eb.tail.as_deref(),
                            default_nums,
                            target_gid,
                            conflict,
                            inf_types,
                            inf_consts,
                        );
                    }
                    if pat_binds_name(pat, var) {
                        break;
                    }
                    let bty = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, var);
                    } else if let PatKind::Ident {
                        name: lname,
                        subpat: None,
                        ..
                    } = &pat.kind
                        && let Some(ie) = init
                        && {
                            fn expr_calls_var_with_local(
                                var: &str,
                                methods: &[&str],
                                lname: &str,
                                e: &Expr,
                            ) -> bool {
                                match &e.kind {
                                    ExprKind::MethodCall(__mc) => {
                                        let MethodCallExpr {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } = __mc.as_ref();
                                        (methods.contains(&method.as_str())
                                            && args.len() == 1
                                            && is_var_path(receiver, var)
                                            && is_var_path(&args[0], lname))
                                            || expr_calls_var_with_local(
                                                var, methods, lname, receiver,
                                            )
                                            || args.iter().any(|a| {
                                                expr_calls_var_with_local(var, methods, lname, a)
                                            })
                                    }
                                    ExprKind::Call { callee, args } => {
                                        expr_calls_var_with_local(var, methods, lname, callee)
                                            || args.iter().any(|a| {
                                                expr_calls_var_with_local(var, methods, lname, a)
                                            })
                                    }
                                    ExprKind::Match { scrutinee, arms } => {
                                        expr_calls_var_with_local(var, methods, lname, scrutinee)
                                            || arms.iter().any(|a| {
                                                expr_calls_var_with_local(
                                                    var, methods, lname, &a.body,
                                                )
                                            })
                                    }
                                    ExprKind::If {
                                        cond,
                                        then_blk,
                                        else_expr,
                                    } => {
                                        expr_calls_var_with_local(var, methods, lname, cond)
                                            || stmts_call_var_with_local(
                                                var,
                                                methods,
                                                lname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                            )
                                            || else_expr.as_deref().is_some_and(|ee| {
                                                expr_calls_var_with_local(var, methods, lname, ee)
                                            })
                                    }
                                    ExprKind::IfLet(__il) => {
                                        let IfLetExpr {
                                            scrutinee,
                                            then_blk,
                                            else_expr,
                                            ..
                                        } = __il.as_ref();
                                        expr_calls_var_with_local(var, methods, lname, scrutinee)
                                            || stmts_call_var_with_local(
                                                var,
                                                methods,
                                                lname,
                                                &then_blk.stmts,
                                                then_blk.tail.as_deref(),
                                            )
                                            || else_expr.as_deref().is_some_and(|ee| {
                                                expr_calls_var_with_local(var, methods, lname, ee)
                                            })
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. } => {
                                        stmts_call_var_with_local(
                                            var,
                                            methods,
                                            lname,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        )
                                    }
                                    ExprKind::While(__wh) => {
                                        let WhileExpr { body: block, .. } = __wh.as_ref();
                                        stmts_call_var_with_local(
                                            var,
                                            methods,
                                            lname,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        )
                                    }
                                    ExprKind::WhileLet(__wl) => {
                                        let WhileLetExpr { body: block, .. } = __wl.as_ref();
                                        stmts_call_var_with_local(
                                            var,
                                            methods,
                                            lname,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        )
                                    }
                                    ExprKind::For(__fe) => {
                                        let ForExpr { body: block, .. } = __fe.as_ref();
                                        stmts_call_var_with_local(
                                            var,
                                            methods,
                                            lname,
                                            &block.stmts,
                                            block.tail.as_deref(),
                                        )
                                    }
                                    ExprKind::Try(inner)
                                    | ExprKind::Unary { expr: inner, .. }
                                    | ExprKind::Field { base: inner, .. } => {
                                        expr_calls_var_with_local(var, methods, lname, inner)
                                    }
                                    _ => false,
                                }
                            }
                            fn stmts_call_var_with_local(
                                var: &str,
                                methods: &[&str],
                                lname: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                            ) -> bool {
                                for s in stmts {
                                    match &s.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if expr_calls_var_with_local(var, methods, lname, expr)
                                            {
                                                return true;
                                            }
                                        }
                                        StmtKind::Let(__ls) => {
                                            let LetStmt { pat, init, .. } = __ls.as_ref();
                                            if let Some(e) = init
                                                && expr_calls_var_with_local(var, methods, lname, e)
                                            {
                                                return true;
                                            }
                                            if pat_binds_name(pat, lname) {
                                                return false;
                                            }
                                        }
                                        StmtKind::Item(_) => {}
                                    }
                                }
                                tail.is_some_and(|t| {
                                    expr_calls_var_with_local(var, methods, lname, t)
                                })
                            }
                            stmts_call_var_with_local(var, methods, lname, &stmts[si + 1..], tail)
                        }
                    {
                        self.unify_generic_enum_variant_push_arg(
                            ie,
                            default_nums,
                            target_gid,
                            conflict,
                            inf_types,
                            inf_consts,
                        );
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if !*conflict && let Some(t) = tail {
            self.collect_generic_enum_push_args_expr(
                var,
                methods,
                t,
                default_nums,
                target_gid,
                conflict,
                inf_types,
                inf_consts,
            );
        }
        self.hint_env.truncate(mark);
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_generic_enum_variant_push_arg(
        &mut self,
        arg: &Expr,
        default_nums: bool,
        target_gid: &mut Option<GenericTypeId>,
        conflict: &mut bool,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if let ExprKind::StructLit(__sl) = &arg.kind
            && let StructLitExpr {
                path: spath,
                fields: sfields,
                ..
            } = __sl.as_ref()
            && let Some((egid, vidx)) = self
                .sema
                .resolve_generic_enum_variant_path(spath, self.mod_id)
        {
            if let Some(prev) = *target_gid {
                if prev != egid {
                    *conflict = true;
                    return;
                }
            } else {
                *target_gid = Some(egid);
            }
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                && let Some(vdecl) = ed.variants.get(vidx)
                && let StructKind::Named(nfs) = &vdecl.kind
            {
                for (fname, fexpr) in sfields {
                    if let Some(nf) = nfs.iter().find(|f| f.name == *fname)
                        && let Some(at) = self.quick_infer_expr_ty_ex(fexpr, default_nums)
                    {
                        self.sema.unify_type_expr(
                            &nf.ty,
                            at,
                            &tpl.generics,
                            inf_types,
                            inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
            }
            return;
        }
        let variant_parts: Option<(&[String], &[Expr])> = match &arg.kind {
            ExprKind::Call { callee, args: ca } => match &callee.kind {
                ExprKind::Path { segs, args: __pa }
                    if __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
                {
                    Some((segs, ca))
                }
                _ => None,
            },
            ExprKind::Path { segs, args: __pa1 }
                if __pa1.parent_ty_args().is_empty() && __pa1.ty_args().is_empty() =>
            {
                Some((segs, &[]))
            }
            _ => None,
        };
        if let Some((segs, cargs)) = variant_parts
            && let Some((egid, vidx)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
        {
            if let Some(prev) = *target_gid {
                if prev != egid {
                    *conflict = true;
                    return;
                }
            } else {
                *target_gid = Some(egid);
            }
            let tpl = self.sema.generic_types[egid.0 as usize].clone();
            if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                && let Some(vdecl) = ed.variants.get(vidx)
                && let StructKind::Tuple(tfs) = &vdecl.kind
                && tfs.len() == cargs.len()
            {
                for (vf, ca) in tfs.iter().zip(cargs.iter()) {
                    if let Some(at) = self.quick_infer_expr_ty_ex(ca, default_nums) {
                        self.sema.unify_type_expr(
                            &vf.ty,
                            at,
                            &tpl.generics,
                            inf_types,
                            inf_consts,
                            tpl.mod_id,
                            None,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_generic_enum_push_args_expr(
        &mut self,
        var: &str,
        methods: &[&str],
        expr: &Expr,
        default_nums: bool,
        target_gid: &mut Option<GenericTypeId>,
        conflict: &mut bool,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if *conflict {
            return;
        }
        match &expr.kind {
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref();
                if methods.contains(&method.as_str())
                    && args.len() == 1
                    && is_var_path(receiver, var)
                {
                    self.unify_generic_enum_variant_push_arg(
                        &args[0],
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                    return;
                }
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    receiver,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                for a in args {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        a,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::Call { callee, args } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    callee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                for a in args {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        a,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::Closure { params, body, .. } => {
                if params.iter().any(|cp| pat_binds_name(&cp.pat, var)) {
                    return;
                }
                let mark = self.hint_env.len();
                for p in params {
                    if let Some(te) = &p.ty
                        && !type_expr_has_infer(te)
                        && let Ok(pt) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                    {
                        self.push_pat_hint_bindings(&p.pat, pt, var);
                    }
                }
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    body,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            ExprKind::Async(__ae) => {
                let AsyncExpr { body: block, .. } = __ae.as_ref();
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    cond,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body,
                    ..
                } = __wl.as_ref();
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    scrutinee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    for pn in pnames {
                        if pn != var {
                            self.hint_env.push((pn, None));
                        }
                    }
                }
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    iter,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let mark = self.hint_env.len();
                if let Some(et) = self.infer_for_iter_elem_ty(iter, true) {
                    self.push_pat_hint_bindings(pat, et, var);
                }
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    cond,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                if let Some(ee) = else_expr {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        ee,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    scrutinee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                } else {
                    let mut pnames = alloc::collections::BTreeSet::new();
                    super::super::super::closures::collect_pat_bindings(pat, &mut pnames);
                    for pn in pnames {
                        if pn != var {
                            self.hint_env.push((pn, None));
                        }
                    }
                }
                self.collect_generic_enum_push_args_stmts(
                    var,
                    methods,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                self.hint_env.truncate(mark);
                if let Some(ee) = else_expr {
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        ee,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    scrutinee,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
                let sty = self.quick_infer_expr_ty(scrutinee);
                for arm in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&arm.pat, st, var);
                    }
                    self.collect_generic_enum_push_args_expr(
                        var,
                        methods,
                        &arm.body,
                        default_nums,
                        target_gid,
                        conflict,
                        inf_types,
                        inf_consts,
                    );
                    self.hint_env.truncate(mark);
                }
            }
            ExprKind::Try(inner)
            | ExprKind::Unary { expr: inner, .. }
            | ExprKind::Field { base: inner, .. } => {
                self.collect_generic_enum_push_args_expr(
                    var,
                    methods,
                    inner,
                    default_nums,
                    target_gid,
                    conflict,
                    inf_types,
                    inf_consts,
                );
            }
            _ => {}
        }
    }
}
