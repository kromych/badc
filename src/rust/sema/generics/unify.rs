//! Generic type-expression unification, impl-target matching, and bound deduction.

use super::*;

impl Sema {
    /// Structurally unify a `TypeExpr` pattern (which may mention `generics`) against a
    /// concrete `TypeId`, populating `inferred_types` and `inferred_consts`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn unify_type_expr(
        &mut self,
        pat: &TypeExpr,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        self.unify_type_expr_inner(
            pat,
            concrete,
            generics,
            inferred_types,
            inferred_consts,
            tpl_mod,
            tpl_self,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn unify_type_expr_allow_never(
        &mut self,
        pat: &TypeExpr,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        self.unify_type_expr_inner(
            pat,
            concrete,
            generics,
            inferred_types,
            inferred_consts,
            tpl_mod,
            tpl_self,
            true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn unify_type_expr_inner(
        &mut self,
        pat: &TypeExpr,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        allow_never: bool,
    ) {
        if concrete == TY_NEVER && !allow_never {
            return;
        }
        match &pat.kind {
            TypeExprKind::Qualified(__qt) => {
                let QualifiedTypeExpr {
                    self_ty: qself,
                    assoc,
                    ..
                } = __qt.as_ref();
                // Reverse-unify `<B as ToOwned>::Owned` against concrete owned types
                // (e.g. `Cow::Owned(String)` -> `B = str`, `Cow::Owned(Vec<T>)` -> `B = [T]`).
                if assoc == "Owned" {
                    let borrowed = if self.is_string_ty(concrete) {
                        Some(TY_STR)
                    } else if let Some(elem) = self.vec_elem_ty(concrete) {
                        Some(self.types.intern_slice(elem))
                    } else if let TypeKind::Struct(st) = self.types.get(concrete) {
                        match st.name.as_str() {
                            "OsString" => self.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("ffi"),
                                    String::from("OsStr"),
                                ],
                                tpl_mod,
                                None,
                            ),
                            "PathBuf" => self.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("path"),
                                    String::from("Path"),
                                ],
                                tpl_mod,
                                None,
                            ),
                            "CString" => self.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("ffi"),
                                    String::from("CStr"),
                                ],
                                tpl_mod,
                                None,
                            ),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let borrowed = borrowed.or_else(|| {
                        let to_owned_tid = self.core_trait_id("borrow", "ToOwned")?;
                        self.sync_trait_impl_index();
                        let pass1 = self
                            .trait_impl_assoc_type_index
                            .get("Owned")
                            .map(|(p1, _)| p1.clone())
                            .unwrap_or_default();
                        for idx in pass1 {
                            let imp = &self.trait_impls[idx];
                            if imp.trait_id != Some(to_owned_tid) || !imp.block.generics.is_empty()
                            {
                                continue;
                            }
                            let imp_mod = imp.mod_id;
                            let target_te = imp.block.target.clone();
                            let Some((owned_te, _, eval_mod)) =
                                self.lookup_trait_impl_or_default_type(imp, "Owned")
                            else {
                                continue;
                            };
                            let resolved_target = imp.resolved_target.or_else(|| {
                                let saved = core::mem::take(&mut self.subst_stack);
                                let r = self.resolve_type(&target_te, imp_mod, None).ok();
                                self.subst_stack = saved;
                                r
                            });
                            let Some(rt) = resolved_target else {
                                continue;
                            };
                            let saved = core::mem::take(&mut self.subst_stack);
                            let owned_ty = self.resolve_type(&owned_te, eval_mod, Some(rt)).ok();
                            self.subst_stack = saved;
                            if owned_ty == Some(concrete) {
                                return Some(rt);
                            }
                        }
                        None
                    });
                    if let Some(b_ty) = borrowed {
                        self.unify_type_expr(
                            qself,
                            b_ty,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                } else if let TypeExprKind::Qualified(__qt) = &pat.kind && let QualifiedTypeExpr {
                    trait_path: Some(tp),
                    ..
                } = __qt.as_ref()
                    && let TypeExprKind::Path {
                        segs: qsegs,
                        args: qargs,
                    } = &qself.kind
                    && qsegs.len() == 1
                    && qargs.is_empty()
                    && generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &qsegs[0] }))
                    && let Some(tid) = self.resolve_trait_path(tp, tpl_mod)
                    && self.resolve_assoc_type(concrete, Some(tid), assoc) == Some(concrete)
                {
                    inferred_types.entry(qsegs[0].clone()).or_insert(concrete);
                }
            }
            TypeExprKind::ImplFn(fb) => {
                let inner_c = self.types.deref_inner(concrete).unwrap_or(concrete);
                let fn_sig = match self.types.get(inner_c).clone() {
                    TypeKind::FnPtr(fp) => Some((fp.params, fp.ret)),
                    TypeKind::DynTrait(dt) => dt.fn_sig,
                    _ => self
                        .closures
                        .get(&inner_c)
                        .map(|ci| (ci.params.clone(), ci.ret)),
                };
                if let Some((fp, fr)) = fn_sig {
                    for (pte, &pt) in fb.params.iter().zip(fp.iter()) {
                        self.unify_type_expr(
                            pte,
                            pt,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                    if let Some(rte) = &fb.ret {
                        self.unify_type_expr(
                            rte,
                            fr,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                }
            }
            TypeExprKind::Infer | TypeExprKind::Never | TypeExprKind::ImplTrait(_) => {}
            TypeExprKind::DynTrait(__dt) => {
                let DynTraitTypeExpr {
                    path,
                    args,
                    assoc_bindings,
                    fn_bound,
                } = __dt.as_ref();
                if let TypeKind::DynTrait(dt) = self.types.get(concrete).clone() {
                    if let (Some(fb), Some((fp, fr))) = (fn_bound, &dt.fn_sig) {
                        for (pte, &pt) in fb.params.iter().zip(fp.iter()) {
                            self.unify_type_expr(
                                pte,
                                pt,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                        if let Some(rte) = &fb.ret {
                            self.unify_type_expr(
                                rte,
                                *fr,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                    let mut ti = 0usize;
                    for ga in args {
                        if let GenericArg::Type(te) = ga
                            && let Some(&ct) = dt.type_args.get(ti)
                        {
                            self.unify_type_expr(
                                te,
                                ct,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                            ti += 1;
                        }
                    }
                    for (aname, ate) in assoc_bindings {
                        if let Some(&(_, at)) = dt.assoc_bindings.iter().find(|(n, _)| n == aname) {
                            self.unify_type_expr(
                                ate,
                                at,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                } else if let Some(fb) = fn_bound {
                    self.unify_fn_bound(
                        fb,
                        concrete,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                } else if let Some(tid) = self.resolve_trait_path(path, tpl_mod) {
                    if !args.is_empty()
                        && let Some(impl_targs) = self.resolve_trait_impl_type_args(concrete, tid)
                    {
                        let mut ti = 0usize;
                        for ga in args {
                            if let GenericArg::Type(te) = ga {
                                if let Some(Some(ct)) = impl_targs.get(ti).copied() {
                                    self.unify_type_expr(
                                        te,
                                        ct,
                                        generics,
                                        inferred_types,
                                        inferred_consts,
                                        tpl_mod,
                                        tpl_self,
                                    );
                                }
                                ti += 1;
                            }
                        }
                    }
                    for (aname, ate) in assoc_bindings {
                        let actual_assoc = self
                            .resolve_assoc_type(concrete, Some(tid), aname)
                            .or_else(|| {
                                (aname == "Output" && Some(tid) == self.core_future_trait_id())
                                    .then(|| {
                                        self.async_futures.get(&concrete).map(|af| af.output_ty)
                                    })
                                    .flatten()
                            });
                        if let Some(at) = actual_assoc {
                            self.unify_type_expr(
                                ate,
                                at,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                }
            }
            TypeExprKind::Path { segs, args } => {
                if segs.len() == 1 && args.is_empty() {
                    let pname = &segs[0];
                    if pname == "Self"
                        && !generics
                            .iter()
                            .any(|g| matches!(g, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == "Self" }))
                    {
                        return;
                    }
                    if let Some(gp) = generics.iter().find(|g| match g {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            name == pname
                        }
                        _ => false,
                    }) {
                        inferred_types.entry(pname.clone()).or_insert(concrete);
                        // If this type parameter carries a `Fn(A) -> R` bound, also unify
                        // its bound parameters and return type against the concrete closure/fnptr!
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                fn_bound: Some(fb), ..
                            } = __tp.as_ref()
                        {
                            self.unify_fn_bound(
                                fb,
                                concrete,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                        return;
                    }
                }
                if segs.len() == 2
                    && segs[1] == "Output"
                    && args.is_empty()
                    && let Some(GenericParam::Type(__tp)) = generics
                        .iter()
                        .find(|g| matches!(g, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == &segs[0] })) && let TypeGenericParam {
                        fn_bound: Some(fb), ..
                    } = __tp.as_ref()
                    && let Some(ret_te) = &fb.ret
                {
                    self.unify_type_expr_inner(
                        ret_te,
                        concrete,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                        allow_never,
                    );
                    return;
                }
                if segs.len() == 2
                    && segs[0] == "Self"
                    && !args.is_empty()
                    && let Some(self_ty) = tpl_self
                {
                    self.sync_trait_impl_index();
                    let aname = segs[1].as_str();
                    let mut gat_found: Option<(usize, Vec<GenericParam>, TypeExpr)> = None;
                    let cands = self
                        .trait_impl_assoc_by_head
                        .get(&super::super::NameHeadRef(
                            aname,
                            super::super::ImplTargetHead::Concrete(self_ty),
                        ))
                        .cloned()
                        .unwrap_or_default();
                    for idx in cands {
                        let imp = &self.trait_impls[idx];
                        if imp.resolved_target == Some(self_ty) {
                            for it in &imp.block.items {
                                if let ItemKind::TypeAlias(__ta) = &it.kind
                                    && let TypeAliasDecl {
                                        name,
                                        generics: agens,
                                        ty: ate,
                                        ..
                                    } = __ta.as_ref()
                                    && name == aname
                                    && !agens.is_empty()
                                {
                                    gat_found = Some((imp.mod_id, agens.clone(), ate.clone()));
                                    break;
                                }
                            }
                            if gat_found.is_some() {
                                break;
                            }
                        }
                    }
                    if let Some((gat_mod, gat_gens, gat_te)) = gat_found {
                        let mut gat_inf_t = BTreeMap::new();
                        let mut gat_inf_c = BTreeMap::new();
                        self.unify_type_expr(
                            &gat_te,
                            concrete,
                            &gat_gens,
                            &mut gat_inf_t,
                            &mut gat_inf_c,
                            gat_mod,
                            Some(self_ty),
                        );
                        for (gp, ga) in gat_gens.iter().zip(args.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(ate)) = (gp, ga)
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
                                && let Some(&bound_ty) = gat_inf_t.get(name)
                            {
                                self.unify_type_expr(
                                    ate,
                                    bound_ty,
                                    generics,
                                    inferred_types,
                                    inferred_consts,
                                    tpl_mod,
                                    tpl_self,
                                );
                            }
                        }
                        return;
                    }
                }
                if !args.is_empty()
                    && let Some(gid) = self.resolve_generic_type_path(segs, tpl_mod)
                {
                    if let GenericTypeKind::Alias(aliased_te) =
                        &self.generic_types[gid.0 as usize].kind
                    {
                        let aliased_te = aliased_te.clone();
                        let tpl_gens = self.generic_types[gid.0 as usize].generics.clone();
                        let alias_mod = self.generic_types[gid.0 as usize].mod_id;
                        let mut alias_inf_types = BTreeMap::new();
                        let mut alias_inf_consts = BTreeMap::new();
                        self.unify_type_expr(
                            &aliased_te,
                            concrete,
                            &tpl_gens,
                            &mut alias_inf_types,
                            &mut alias_inf_consts,
                            alias_mod,
                            tpl_self,
                        );
                        for (gp, ga) in tpl_gens.iter().zip(args.iter()) {
                            match (gp, ga) {
                                (GenericParam::Type(__tp), GenericArg::Type(ate)) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    if let Some(&bound_ty) = alias_inf_types.get(name) {
                                        self.unify_type_expr(
                                            ate,
                                            bound_ty,
                                            generics,
                                            inferred_types,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                (GenericParam::Const(__cp), GenericArg::Const(ce)) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    let mut inner_ce = ce;
                                    while let ExprKind::Block { block, .. } = &inner_ce.kind {
                                        if block.stmts.is_empty()
                                            && let Some(t) = block.tail.as_deref()
                                        {
                                            inner_ce = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let Some(&(cv, _)) = alias_inf_consts.get(name)
                                        && let ExprKind::Path {
                                            segs: cs,
                                            args: __pa,
                                        } = &inner_ce.kind
                                        && cs.len() == 1
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                (GenericParam::Const(__cp), GenericArg::Type(sub_te)) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    if let Some(&(cv, _)) = alias_inf_consts.get(name)
                                        && let TypeExprKind::Path { segs: cs, args: ca } =
                                            &sub_te.kind
                                        && cs.len() == 1
                                        && ca.is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        return;
                    }
                    if let Some((cgid, cargs)) = self.mono_type_origin.get(&concrete).cloned()
                        && cgid == gid
                    {
                        for (ga, ma) in args.iter().zip(cargs.iter()) {
                            match (ga, ma) {
                                (GenericArg::Type(sub_te), MonoArg::Type(sub_tid)) => {
                                    self.unify_type_expr_inner(
                                        sub_te,
                                        *sub_tid,
                                        generics,
                                        inferred_types,
                                        inferred_consts,
                                        tpl_mod,
                                        tpl_self,
                                        true,
                                    );
                                }
                                (GenericArg::Type(sub_te), MonoArg::Const(cv)) => {
                                    if let TypeExprKind::Path { segs: cs, args: ca } = &sub_te.kind
                                        && cs.len() == 1
                                        && ca.is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            *cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                (GenericArg::Const(ce), MonoArg::Const(cv)) => {
                                    let mut inner_ce = ce;
                                    while let ExprKind::Block { block, .. } = &inner_ce.kind {
                                        if block.stmts.is_empty()
                                            && let Some(t) = block.tail.as_deref()
                                        {
                                            inner_ce = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let ExprKind::Path {
                                        segs: cs,
                                        args: __pa,
                                    } = &inner_ce.kind
                                        && cs.len() == 1
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            *cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            TypeExprKind::Ref {
                mutable: p_mut,
                inner: p_in,
            } => {
                if let TypeKind::Ref { inner: c_in, .. } = self.types.get(concrete).clone() {
                    // Allow `&[T]` pattern to unify against `&[E; N]` unsized coercion!
                    if let (TypeExprKind::Slice(p_elem), TypeKind::Array { elem: c_elem, .. }) =
                        (&p_in.kind, self.types.get(c_in).clone())
                    {
                        self.unify_type_expr(
                            p_elem,
                            c_elem,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    } else {
                        let before = inferred_types.len() + inferred_consts.len();
                        self.unify_type_expr(
                            p_in,
                            c_in,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                        // Also allow smart-pointer and nested-ref Deref coercion during inference
                        // (e.g. `&Rc<Cell<T>>` / `&Box<T>` / `&mut &mut Serializer<W, F>` unified
                        // against `&Cell<U>` / `&U` / `&mut Serializer<W, F>`).
                        if inferred_types.len() + inferred_consts.len() == before
                            && let Some(dt) = self
                                .rc_inner_ty(c_in)
                                .or_else(|| self.box_inner_ty(c_in))
                                .or_else(|| {
                                    if !matches!(p_in.kind, TypeExprKind::Ref { .. })
                                        && let TypeKind::Ref {
                                            mutable: c2_mut,
                                            inner: dt,
                                        } = self.types.get(c_in).clone()
                                        && (!*p_mut || c2_mut)
                                    {
                                        Some(dt)
                                    } else {
                                        None
                                    }
                                })
                        {
                            self.unify_type_expr(
                                p_in,
                                dt,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                }
            }
            TypeExprKind::Ptr { inner: p_in, .. } => {
                let c_inner = match self.types.get(concrete) {
                    TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => Some(*inner),
                    _ => None,
                };
                if let Some(c_in) = c_inner {
                    self.unify_type_expr(
                        p_in,
                        c_in,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
            }
            TypeExprKind::Slice(p_elem) => {
                let c_elem = match self.types.get(concrete) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => self.vec_elem_ty(concrete).or_else(|| {
                        let bin = self.box_inner_ty(concrete)?;
                        match self.types.get(bin) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => None,
                        }
                    }),
                };
                if let Some(ce) = c_elem {
                    self.unify_type_expr(
                        p_elem,
                        ce,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
            }
            TypeExprKind::Array(p_elem, p_len) => {
                if let TypeKind::Array { elem: ce, len } = self.types.get(concrete).clone() {
                    self.unify_type_expr(
                        p_elem,
                        ce,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                    if let ExprKind::Path { segs, args: __pa } = &p_len.kind
                        && segs.len() == 1
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        self.bind_const_param(
                            &segs[0],
                            len as i128,
                            generics,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                }
            }
            TypeExprKind::Tuple(p_elems) => {
                if let TypeKind::Tuple(ct) = self.types.get(concrete).clone() {
                    for (pe, ce) in p_elems.iter().zip(ct.elems.iter()) {
                        self.unify_type_expr(
                            pe,
                            *ce,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                }
            }
            TypeExprKind::FnPtr(__fp) => {
                let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
                let (c_params, c_ret) = match self.types.get(concrete).clone() {
                    TypeKind::FnPtr(fp) => (fp.params, fp.ret),
                    _ => match self.closures.get(&concrete) {
                        Some(ci) => (ci.params.clone(), ci.ret),
                        None => return,
                    },
                };
                for (pp, cp) in params.iter().zip(c_params.iter()) {
                    self.unify_type_expr(
                        pp,
                        *cp,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
                if let Some(pr) = ret {
                    self.unify_type_expr(
                        pr,
                        c_ret,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn unify_fn_bound(
        &mut self,
        fb: &FnBound,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        let fn_inner = self.peel_fn_wrappers(concrete);
        let (c_params, c_ret) = if let Some(ci) = self
            .closures
            .get(&concrete)
            .or_else(|| self.closures.get(&fn_inner))
        {
            (ci.params.clone(), ci.ret)
        } else if let TypeKind::FnPtr(fp) = self.types.get(concrete) {
            (fp.params.clone(), fp.ret)
        } else if let TypeKind::FnPtr(fp) = self.types.get(fn_inner) {
            (fp.params.clone(), fp.ret)
        } else if let TypeKind::DynTrait(dt) = self.types.get(concrete)
            && let Some((ps, r)) = &dt.fn_sig
        {
            (ps.clone(), *r)
        } else if let TypeKind::DynTrait(dt) = self.types.get(fn_inner)
            && let Some((ps, r)) = &dt.fn_sig
        {
            (ps.clone(), *r)
        } else {
            return;
        };
        for (pp, cp) in fb.params.iter().zip(c_params.iter()) {
            self.unify_type_expr(
                pp,
                *cp,
                generics,
                inferred_types,
                inferred_consts,
                tpl_mod,
                tpl_self,
            );
        }
        if let Some(pr) = &fb.ret {
            let eff_ret = if fb.is_async {
                let fut_tid = self.core_future_trait_id();
                self.resolve_assoc_type(c_ret, fut_tid, "Output")
                    .unwrap_or(c_ret)
            } else {
                c_ret
            };
            self.unify_type_expr(
                pr,
                eff_ret,
                generics,
                inferred_types,
                inferred_consts,
                tpl_mod,
                tpl_self,
            );
        }
    }

    pub(super) fn bind_const_param(
        &mut self,
        cname: &str,
        val: i128,
        generics: &[GenericParam],
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        if let Some(GenericParam::Const(__cp)) = generics
            .iter()
            .find(|g| matches!(g, GenericParam::Const(__cp2) if { let ConstGenericParam { name, .. } = __cp2.as_ref(); name == cname })) && let ConstGenericParam { ty, .. } = __cp.as_ref()
        {
            let cty = self.resolve_type(ty, tpl_mod, tpl_self).unwrap_or(TY_USIZE);
            inferred_consts
                .entry(String::from(cname))
                .or_insert((val, cty));
        }
    }

    pub(crate) fn sync_generic_impl_index(&mut self) {
        let cur_len = self.generic_impls.len();
        if self.generic_impl_index_len == cur_len {
            return;
        }
        if self.generic_impl_index_len > cur_len {
            self.generic_impl_method_index.clear();
            self.generic_impl_by_gid_method.clear();
            self.generic_impls_by_gid.clear();
            self.generic_impl_const_index.clear();
            self.generic_impl_index_len = 0;
        }
        let saved_subst = core::mem::take(&mut self.subst_stack);
        for idx in self.generic_impl_index_len..cur_len {
            let imp_mod = self.generic_impls[idx].mod_id;
            let target_gid = match &self.generic_impls[idx].block.target.kind {
                TypeExprKind::Path { segs, .. } => {
                    self.resolve_generic_type_path(segs, imp_mod).or_else(|| {
                        self.resolve_type_path(segs, imp_mod, None)
                            .and_then(|tid| self.mono_type_origin.get(&tid).map(|&(g, _)| g))
                    })
                }
                _ => None,
            };
            let unwrapped_gid = target_gid.map(|g| self.unwrap_generic_type_alias(g));
            if let Some(tgid) = target_gid {
                self.generic_impls_by_gid.entry(tgid).or_default().push(idx);
                if let Some(ugid) = unwrapped_gid
                    && ugid != tgid
                {
                    self.generic_impls_by_gid.entry(ugid).or_default().push(idx);
                }
            }
            let block = Rc::clone(&self.generic_impls[idx].block);
            for (item_idx, it) in block.items.iter().enumerate() {
                match &it.kind {
                    ItemKind::Fn(f) => {
                        self.generic_impl_method_index
                            .entry(f.name.clone())
                            .or_default()
                            .push((idx, item_idx));
                        if let Some(tgid) = target_gid {
                            self.generic_impl_by_gid_method
                                .entry((tgid, f.name.clone()))
                                .or_default()
                                .push((idx, item_idx));
                            if let Some(ugid) = unwrapped_gid
                                && ugid != tgid
                            {
                                self.generic_impl_by_gid_method
                                    .entry((ugid, f.name.clone()))
                                    .or_default()
                                    .push((idx, item_idx));
                            }
                        }
                    }
                    ItemKind::Const(c) => {
                        self.generic_impl_const_index
                            .entry(c.name.clone())
                            .or_default()
                            .push((idx, item_idx));
                    }
                    _ => {}
                }
            }
        }
        self.subst_stack = saved_subst;
        self.generic_impl_index_len = cur_len;
    }

    /// Find a generic `impl` block matching `target_ty` that defines a method named `method`.
    pub(crate) fn find_generic_impl_method(
        &mut self,
        target_ty: TypeId,
        method: &str,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        self.sync_generic_impl_index();
        let cur_len = self.generic_impls.len();
        if self.generic_impl_method_cache.0 != cur_len {
            self.generic_impl_method_cache.1.clear();
            self.generic_impl_method_cache.0 = cur_len;
        }
        if let Some(cached) = self
            .generic_impl_method_cache
            .1
            .get(&TypeNameRef(target_ty, method))
        {
            let (idx, subst, item_idx) = cached.as_ref()?;
            let imp = &self.generic_impls[*idx];
            let item = &imp.block.items[*item_idx];
            if let ItemKind::Fn(f) = &item.kind {
                return Some((
                    *idx,
                    subst.clone(),
                    f.as_ref().clone(),
                    item.attrs.clone(),
                    imp.mod_id,
                    imp.file,
                ));
            }
            return None;
        }
        let cands = self.generic_impl_method_index.get(method).cloned()?;
        for (idx, item_idx) in cands {
            let imp_mod = self.generic_impls[idx].mod_id;
            let imp_file = self.generic_impls[idx].file;
            let block = Rc::clone(&self.generic_impls[idx].block);
            if let Some(mut subst) = self.match_impl_target_with_trait_args_where(
                &block.generics,
                &block.target,
                target_ty,
                None,
                &[],
                &[],
                &block.where_assoc_bounds,
                &block.where_trait_bounds,
                imp_mod,
                false,
            ) {
                if !self.satisfies_subst_bounds_for_self(
                    &subst,
                    &block.generics,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) || !self.satisfies_where_trait_bounds(
                    &subst,
                    &block.generics,
                    &block.where_trait_bounds,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) {
                    continue;
                }
                self.bind_generic_trait_bound_args(
                    &block.generics,
                    imp_mod,
                    Some(target_ty),
                    &mut subst,
                );
                if !block.where_trait_bounds.is_empty() {
                    self.bind_where_trait_bound_args(
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(target_ty),
                        &mut subst,
                    );
                }
                let item = &block.items[item_idx];
                if let ItemKind::Fn(f) = &item.kind {
                    if self.generic_impls.len() == cur_len {
                        if self.generic_impl_method_cache.1.len() >= 150_000 {
                            self.generic_impl_method_cache.1.clear();
                            self.generic_impl_method_cache.1.shrink_to(16_384);
                        }
                        self.generic_impl_method_cache.1.insert(
                            (target_ty, String::from(method)),
                            Some((idx, subst.clone(), item_idx)),
                        );
                    }
                    return Some((
                        idx,
                        subst,
                        f.as_ref().clone(),
                        item.attrs.clone(),
                        imp_mod,
                        imp_file,
                    ));
                }
            }
        }
        if self.generic_impls.len() == cur_len {
            if self.generic_impl_method_cache.1.len() >= 150_000 {
                self.generic_impl_method_cache.1.clear();
                self.generic_impl_method_cache.1.shrink_to(16_384);
            }
            self.generic_impl_method_cache
                .1
                .insert((target_ty, String::from(method)), None);
        }
        None
    }

    /// Find a generic `impl` block matching `target_ty` that defines an associated `const`.
    pub(crate) fn resolve_generic_impl_const(
        &mut self,
        target_ty: TypeId,
        const_name: &str,
    ) -> Option<(ConstVal, TypeId)> {
        if let Some(cached) = self
            .generic_impl_const_cache
            .get(&(target_ty, String::from(const_name)))
        {
            return Some(cached.clone());
        }
        self.sync_generic_impl_index();
        let cands = self.generic_impl_const_index.get(const_name)?.clone();
        for (idx, item_idx) in cands {
            let imp_mod = self.generic_impls[idx].mod_id;
            let block = Rc::clone(&self.generic_impls[idx].block);
            if let Some(subst) = self.match_impl_target_with_trait_args_where(
                &block.generics,
                &block.target,
                target_ty,
                None,
                &[],
                &[],
                &block.where_assoc_bounds,
                &block.where_trait_bounds,
                imp_mod,
                false,
            ) && let ItemKind::Const(cdecl) = &block.items[item_idx].kind
            {
                let prev_touched = self.const_eval_touched_async;
                self.const_eval_touched_async = false;
                self.push_subst(subst.clone());
                let res = (|| -> Result<(ConstVal, TypeId), RustError> {
                    let cty = self.resolve_type(&cdecl.ty, imp_mod, Some(target_ty))?;
                    match self.eval_const_expr(&cdecl.init, Some(cty), imp_mod, Some(target_ty)) {
                        Ok(v) => Ok(v),
                        Err(_) if cty == TY_UNIT => Ok((ConstVal::Unit, TY_UNIT)),
                        Err(e) => Err(e),
                    }
                })();
                self.pop_subst();
                let touched = self.const_eval_touched_async;
                self.const_eval_touched_async = prev_touched || touched;
                if let Ok((cv, cty)) = res {
                    if touched && !self.async_layouts_finalized && self.const_eval_depth == 0 {
                        let gid = self.register_deferred_async_const(
                            Some((target_ty, String::from(const_name))),
                            &cv,
                            cty,
                            cdecl.init.clone(),
                            imp_mod,
                            Some(target_ty),
                            Some(subst),
                            cdecl.span,
                        );
                        return Some((ConstVal::DeferredGlobal(gid), cty));
                    }
                    self.generic_impl_const_cache
                        .insert((target_ty, String::from(const_name)), (cv.clone(), cty));
                    return Some((cv, cty));
                }
            }
        }
        None
    }

    /// Match an `impl<...> TargetType` header against a concrete `TypeId`, returning
    /// the concrete `SubstEnv` for the impl's generic parameters if it matches.
    pub(crate) fn match_impl_target(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        impl_mod: usize,
    ) -> Option<SubstEnv> {
        self.match_impl_target_with_trait_args(
            impl_generics,
            impl_target,
            concrete_ty,
            None,
            &[],
            &[],
            impl_mod,
        )
    }

    /// Deduce remaining type/const params from associated-type bounds such as
    /// `impl<W: Word, const N: usize, G: Generator<Output = [W; N]>> BlockRng<G>`
    /// or `impl<T, P: TypedValueParser<Value = T>> AnyValueParser for P`.
    pub(crate) fn deduce_assoc_bounds(
        &mut self,
        impl_generics: &[GenericParam],
        impl_mod: usize,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        self.deduce_assoc_bounds_with_self(impl_generics, impl_mod, None, inf_types, inf_consts);
    }

    pub(crate) fn resolve_trait_impl_generic_args(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
    ) -> Option<Vec<Option<MonoArg>>> {
        if let TypeKind::DynTrait(dt) = self.types.get(concrete_ty).clone()
            && dt.trait_id == trait_id.0 as usize
            && !dt.type_args.is_empty()
        {
            return Some(
                dt.type_args
                    .into_iter()
                    .map(|t| Some(MonoArg::Type(t)))
                    .collect(),
            );
        }
        if self.deduce_assoc_depth >= 10 {
            return None;
        }
        self.sync_trait_impl_index();
        let idxs = self.collect_trait_impl_candidates(trait_id, concrete_ty);
        if idxs.is_empty() {
            return None;
        }
        let tr_mod = self.traits[trait_id.0 as usize].mod_id;
        let tr_gens = self.traits[trait_id.0 as usize].decl.generics.clone();
        self.deduce_assoc_depth += 1;
        let mut merged: Option<Vec<Option<MonoArg>>> = None;
        let mut any_match = false;
        let resolve_imp_args =
            |this: &mut Self, imp_targs: &[GenericArg], imp_mod: usize| -> Vec<Option<MonoArg>> {
                let mut out: Vec<Option<MonoArg>> = imp_targs
                    .iter()
                    .enumerate()
                    .map(|(gi, ga)| match ga {
                        GenericArg::Type(te) => this
                            .resolve_type(te, imp_mod, Some(concrete_ty))
                            .ok()
                            .map(MonoArg::Type),
                        GenericArg::Const(ce) => {
                            let exp_cty = tr_gens.get(gi).and_then(|gp| match gp {
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { ty, .. } = __cp.as_ref();
                                    this.resolve_type(ty, tr_mod, None).ok()
                                }
                                _ => None,
                            });
                            this.eval_const_expr(ce, exp_cty, imp_mod, Some(concrete_ty))
                                .ok()
                                .and_then(|(cv, _)| cv.as_i128())
                                .map(MonoArg::Const)
                        }
                    })
                    .collect();
                for gp in tr_gens.iter().skip(out.len()) {
                    match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref() =>
                        {
                            out.push(
                                this.resolve_type(def_te, tr_mod, Some(concrete_ty))
                                    .ok()
                                    .map(MonoArg::Type),
                            );
                        }
                        GenericParam::Const(__cp)
                            if let ConstGenericParam {
                                ty,
                                default: Some(def_ce),
                                ..
                            } = __cp.as_ref() =>
                        {
                            let exp_cty = this.resolve_type(ty, tr_mod, None).ok();
                            out.push(
                                this.eval_const_expr(def_ce, exp_cty, tr_mod, Some(concrete_ty))
                                    .ok()
                                    .and_then(|(cv, _)| cv.as_i128())
                                    .map(MonoArg::Const),
                            );
                        }
                        _ => out.push(None),
                    }
                }
                out
            };
        for idx in idxs {
            if let Some(rt) = self.trait_impls[idx].resolved_target {
                if rt != concrete_ty {
                    continue;
                }
                let imp_mod = self.trait_impls[idx].mod_id;
                let block = Rc::clone(&self.trait_impls[idx].block);
                let imp_targs = block
                    .trait_path
                    .as_ref()
                    .map_or(&[][..], |(_, a)| a.as_slice());
                let saved = core::mem::take(&mut self.subst_stack);
                let cand = resolve_imp_args(self, imp_targs, imp_mod);
                self.subst_stack = saved;
                if cand.iter().any(Option::is_some) {
                    if !any_match {
                        merged = Some(cand);
                        any_match = true;
                    } else if let Some(ref mut acc) = merged {
                        for (a, c) in acc.iter_mut().zip(cand.iter()) {
                            if *a != *c {
                                *a = None;
                            }
                        }
                    }
                }
                continue;
            }
            let imp_mod = self.trait_impls[idx].mod_id;
            let block = Rc::clone(&self.trait_impls[idx].block);
            if block.generics.is_empty() {
                let saved = core::mem::take(&mut self.subst_stack);
                let resolved = self.resolve_type(&block.target, imp_mod, None).ok();
                self.subst_stack = saved;
                if let Some(rt) = resolved {
                    self.trait_impls[idx].resolved_target = Some(rt);
                    if rt != concrete_ty {
                        continue;
                    }
                    let imp_targs = block
                        .trait_path
                        .as_ref()
                        .map_or(&[][..], |(_, a)| a.as_slice());
                    let saved = core::mem::take(&mut self.subst_stack);
                    let cand = resolve_imp_args(self, imp_targs, imp_mod);
                    self.subst_stack = saved;
                    if cand.iter().any(Option::is_some) {
                        if !any_match {
                            merged = Some(cand);
                            any_match = true;
                        } else if let Some(ref mut acc) = merged {
                            for (a, c) in acc.iter_mut().zip(cand.iter()) {
                                if *a != *c {
                                    *a = None;
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let blanket_fn_bound =
                if let Some(bname) = traits::blanket_target_param(&block.generics, &block.target) {
                    let is_callable = self.closures.contains_key(&concrete_ty)
                        || matches!(self.types.get(concrete_ty), TypeKind::FnPtr(_));
                    if !is_callable {
                        continue;
                    }
                    let fb_opt = block.generics.iter().find_map(|gp| match gp {
                        GenericParam::Type(__tp)
                            if let TypeGenericParam {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && name == bname =>
                        {
                            Some(fb.clone())
                        }
                        _ => None,
                    });
                    let Some(fb) = fb_opt else {
                        continue;
                    };
                    Some((String::from(bname), fb))
                } else {
                    None
                };
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let saved = core::mem::take(&mut self.subst_stack);
            let target_ok = if let Some((bname, fb)) = blanket_fn_bound {
                inf_t.insert(bname, concrete_ty);
                self.unify_fn_bound(
                    &fb,
                    concrete_ty,
                    &block.generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    Some(concrete_ty),
                );
                inf_t.len() > 1
            } else {
                self.unify_type_expr(
                    &block.target,
                    concrete_ty,
                    &block.generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                self.push_subst(SubstEnv {
                    types: inf_t.clone(),
                    consts: inf_c.clone(),
                    ..SubstEnv::default()
                });
                let ok = self
                    .resolve_type(&block.target, imp_mod, Some(concrete_ty))
                    .ok()
                    == Some(concrete_ty);
                self.pop_subst();
                ok
            };
            if target_ok {
                self.deduce_assoc_bounds_with_self(
                    &block.generics,
                    imp_mod,
                    Some(concrete_ty),
                    &mut inf_t,
                    &mut inf_c,
                );
                let imp_targs = block
                    .trait_path
                    .as_ref()
                    .map_or(&[][..], |(_, a)| a.as_slice());
                let needs_wtb = !block.where_trait_bounds.is_empty()
                    && block.generics.iter().any(|gp| {
                        matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_t.contains_key(name) })
                    });
                if needs_wtb {
                    self.deduce_where_trait_bound_args(
                        &block.generics,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        &mut inf_t,
                        &mut inf_c,
                    );
                }
                self.push_subst(SubstEnv {
                    types: inf_t,
                    consts: inf_c,
                    ..SubstEnv::default()
                });
                let cand = resolve_imp_args(self, imp_targs, imp_mod);
                self.pop_subst();
                if cand.iter().any(Option::is_some) {
                    if !any_match {
                        merged = Some(cand);
                        any_match = true;
                    } else if let Some(ref mut acc) = merged {
                        for (a, c) in acc.iter_mut().zip(cand.iter()) {
                            if *a != *c {
                                *a = None;
                            }
                        }
                    }
                }
            }
            self.subst_stack = saved;
        }
        self.deduce_assoc_depth -= 1;
        merged.filter(|v| v.iter().any(Option::is_some))
    }

    pub(crate) fn resolve_trait_impl_type_args(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
    ) -> Option<Vec<Option<TypeId>>> {
        let gargs = self.resolve_trait_impl_generic_args(concrete_ty, trait_id)?;
        let tys: Vec<Option<TypeId>> = gargs
            .into_iter()
            .filter_map(|ma| match ma {
                Some(MonoArg::Type(t)) => Some(Some(t)),
                None => Some(None),
                Some(MonoArg::Const(_)) => None,
            })
            .collect();
        if tys.iter().any(Option::is_some) {
            Some(tys)
        } else {
            None
        }
    }

    pub(crate) fn deduce_where_trait_bound_args(
        &mut self,
        impl_generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        impl_mod: usize,
        self_ty: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if where_trait_bounds.is_empty()
            || self.assoc_type_active.len() >= 24
            || self.deduce_assoc_depth >= 4
        {
            return;
        }
        let has_unbound_gp = |wt_args: &[GenericArg], inf: &BTreeMap<String, TypeId>| -> bool {
            impl_generics.iter().any(|gp| {
                let GenericParam::Type(__tp) = gp else {
                    return false;
                };
                let TypeGenericParam { name, .. } = __tp.as_ref();
                !inf.contains_key(name)
                    && wt_args.iter().any(|ga| match ga {
                        GenericArg::Type(te) => {
                            crate::rust::sema::body::ast_util::type_expr_mentions_ident(te, name)
                        }
                        GenericArg::Const(_) => false,
                    })
            })
        };
        if !where_trait_bounds
            .iter()
            .any(|(_, _, wa)| !wa.is_empty() && has_unbound_gp(wa, inf_types))
        {
            return;
        }
        self.deduce_assoc_depth += 1;
        for _ in 0..2 {
            let before = inf_types.len() + inf_consts.len();
            for (lhs_te, tpath, wt_args) in where_trait_bounds {
                if wt_args.is_empty() || !has_unbound_gp(wt_args, inf_types) {
                    continue;
                }
                let Some(req_tid) = self.resolve_trait_path(tpath, impl_mod) else {
                    continue;
                };
                let saved = core::mem::take(&mut self.subst_stack);
                self.subst_stack.push(SubstEnv {
                    types: inf_types.clone(),
                    consts: inf_consts.clone(),
                    ..SubstEnv::default()
                });
                let lhs_ty_opt = self.resolve_type(lhs_te, impl_mod, self_ty).ok();
                self.subst_stack = saved;
                let Some(lhs_ty) = lhs_ty_opt else {
                    continue;
                };
                if let Some(actual_targs) = self.resolve_trait_impl_type_args(lhs_ty, req_tid) {
                    for (ga, aty_opt) in wt_args.iter().zip(actual_targs.iter()) {
                        if let (GenericArg::Type(te), Some(aty)) = (ga, *aty_opt) {
                            self.unify_type_expr(
                                te,
                                aty,
                                impl_generics,
                                inf_types,
                                inf_consts,
                                impl_mod,
                                self_ty,
                            );
                        }
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
        self.deduce_assoc_depth -= 1;
    }

    pub(crate) fn deduce_assoc_bounds_with_self(
        &mut self,
        impl_generics: &[GenericParam],
        impl_mod: usize,
        self_ty: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if self.assoc_type_active.len() >= 24 || self.deduce_assoc_depth >= 10 {
            return;
        }
        self.deduce_assoc_depth += 1;
        for pass in 0..3 {
            let before = inf_types.len() + inf_consts.len();
            for gp in impl_generics {
                let GenericParam::Type(__tp) = gp else {
                    continue;
                };
                let TypeGenericParam {
                    name,
                    assoc_bounds,
                    trait_bound_args,
                    ..
                } = __tp.as_ref();
                if assoc_bounds.is_empty() && trait_bound_args.is_empty() {
                    continue;
                }
                let Some(&bound_ty) = inf_types.get(name) else {
                    continue;
                };
                for (tpath, raw_targs) in trait_bound_args {
                    if raw_targs.is_empty() {
                        continue;
                    }
                    let Some(req_tid) = self.resolve_trait_path(tpath, impl_mod) else {
                        continue;
                    };
                    if let Some(actual_gargs) =
                        self.resolve_trait_impl_generic_args(bound_ty, req_tid)
                    {
                        for (gi, ga) in raw_targs.iter().enumerate() {
                            match (ga, actual_gargs.get(gi).and_then(|x| x.as_ref())) {
                                (GenericArg::Type(te), Some(&MonoArg::Type(at))) => {
                                    self.unify_type_expr(
                                        te,
                                        at,
                                        impl_generics,
                                        inf_types,
                                        inf_consts,
                                        impl_mod,
                                        self_ty,
                                    );
                                }
                                (GenericArg::Const(ce), Some(&MonoArg::Const(cv))) => {
                                    if let ExprKind::Path { segs, args: __pa } = &ce.kind
                                        && segs.len() == 1
                                        && __pa.parent_ty_args().is_empty()
                                        && __pa.ty_args().is_empty()
                                        && !inf_consts.contains_key(&segs[0])
                                        && let Some(GenericParam::Const(__cp)) =
                                            impl_generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Const(__cp3) if { let ConstGenericParam { name: cn, .. } = __cp3.as_ref(); cn == &segs[0] })
                                            }) && let ConstGenericParam { ty, .. } = __cp.as_ref()
                                        && let Ok(cty) = self.resolve_type(ty, impl_mod, self_ty)
                                    {
                                        inf_consts.insert(segs[0].clone(), (cv, cty));
                                    }
                                }
                                (GenericArg::Type(te), Some(&MonoArg::Const(cv))) => {
                                    if let TypeExprKind::Path { segs, args } = &te.kind
                                        && segs.len() == 1
                                        && args.is_empty()
                                        && !inf_consts.contains_key(&segs[0])
                                        && let Some(GenericParam::Const(__cp)) =
                                            impl_generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Const(__cp4) if { let ConstGenericParam { name: cn, .. } = __cp4.as_ref(); cn == &segs[0] })
                                            }) && let ConstGenericParam { ty, .. } = __cp.as_ref()
                                        && let Ok(cty) = self.resolve_type(ty, impl_mod, self_ty)
                                    {
                                        inf_consts.insert(segs[0].clone(), (cv, cty));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                for (tpath, assoc_name, assoc_te) in assoc_bounds {
                    let req_tid = self.resolve_trait_path(tpath, impl_mod);
                    let mut resolved_targs = Vec::new();
                    if let Some((_, raw_targs)) = trait_bound_args.iter().find(|(bp, _)| {
                        bp == tpath
                            || (req_tid.is_some()
                                && self.resolve_trait_path(bp, impl_mod) == req_tid)
                    }) && !raw_targs.is_empty()
                    {
                        self.push_subst(SubstEnv {
                            types: inf_types.clone(),
                            consts: inf_consts.clone(),
                            ..SubstEnv::default()
                        });
                        for ga in raw_targs {
                            if let GenericArg::Type(te) = ga
                                && let Ok(t) = self.resolve_type(te, impl_mod, self_ty)
                            {
                                resolved_targs.push(t);
                            }
                        }
                        self.pop_subst();
                    }
                    let actual_assoc = if !resolved_targs.is_empty() {
                        self.resolve_assoc_type_with_args(
                            bound_ty,
                            req_tid,
                            &resolved_targs,
                            assoc_name,
                            &[],
                            impl_mod,
                            self_ty,
                            Span::default(),
                        )
                    } else {
                        self.resolve_assoc_type(bound_ty, req_tid, assoc_name)
                            .or_else(|| {
                                req_tid.and_then(|_| {
                                    self.resolve_assoc_type(bound_ty, None, assoc_name)
                                })
                            })
                    };
                    if let Some(actual_assoc) = actual_assoc
                        && !(pass == 0
                            && actual_assoc == TY_NEVER
                            && req_tid == self.core_future_trait_id()
                            && assoc_name == "Output")
                    {
                        self.unify_type_expr(
                            assoc_te,
                            actual_assoc,
                            impl_generics,
                            inf_types,
                            inf_consts,
                            impl_mod,
                            self_ty,
                        );
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
        self.deduce_assoc_depth -= 1;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_impl_target_with_trait_args(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        trait_id: Option<TraitId>,
        trait_args: &[GenericArg],
        trait_arg_tys: &[TypeId],
        impl_mod: usize,
    ) -> Option<SubstEnv> {
        self.match_impl_target_with_trait_args_ex(
            impl_generics,
            impl_target,
            concrete_ty,
            trait_id,
            trait_args,
            trait_arg_tys,
            impl_mod,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_impl_target_with_trait_args_ex(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        trait_id: Option<TraitId>,
        trait_args: &[GenericArg],
        trait_arg_tys: &[TypeId],
        impl_mod: usize,
        allow_unbound_trait_params: bool,
    ) -> Option<SubstEnv> {
        self.match_impl_target_with_trait_args_where(
            impl_generics,
            impl_target,
            concrete_ty,
            trait_id,
            trait_args,
            trait_arg_tys,
            &[],
            &[],
            impl_mod,
            allow_unbound_trait_params,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_impl_target_with_trait_args_where(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        trait_id: Option<TraitId>,
        trait_args: &[GenericArg],
        trait_arg_tys: &[TypeId],
        where_assoc_bounds: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        impl_mod: usize,
        allow_unbound_trait_params: bool,
    ) -> Option<SubstEnv> {
        // Built-in marker `core::__FnPtrImpl<__F>` matches any `TypeKind::FnPtr(_)`
        // (binding `__F = concrete_ty` so each function pointer type gets its own
        // monomorphization for `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`, `Debug`, `Pointer`).
        if let TypeExprKind::Path { segs, args } = &impl_target.kind
            && segs.last().map(String::as_str) == Some("__FnPtrImpl")
            && args.len() == 1
        {
            if !matches!(self.types.get(concrete_ty), TypeKind::FnPtr(_)) {
                return None;
            }
            if let GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs: ps, args: pa },
                ..
            }) = &args[0]
                && ps.len() == 1
                && pa.is_empty()
            {
                let mut subst = SubstEnv::default();
                subst.types.insert(ps[0].clone(), concrete_ty);
                let mut args_ok = true;
                if !trait_arg_tys.is_empty() {
                    let saved_stack = core::mem::take(&mut self.subst_stack);
                    self.subst_stack.push(subst.clone());
                    for (i, &aty) in trait_arg_tys.iter().enumerate() {
                        if let Some(ga) = trait_args.get(i) {
                            if let GenericArg::Type(te) = ga
                                && self.resolve_type(te, impl_mod, Some(concrete_ty)).ok()
                                    != Some(aty)
                            {
                                args_ok = false;
                                break;
                            }
                        } else if let Some(tid) = trait_id
                            && let Some(GenericParam::Type(__tp)) =
                                self.traits[tid.0 as usize].decl.generics.get(i).cloned()
                            && let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
                        {
                            let tmod = self.traits[tid.0 as usize].mod_id;
                            if self.resolve_type(def_te, tmod, Some(concrete_ty)).ok() != Some(aty)
                            {
                                args_ok = false;
                                break;
                            }
                        } else {
                            args_ok = false;
                            break;
                        }
                    }
                    self.subst_stack = saved_stack;
                }
                return if args_ok { Some(subst) } else { None };
            }
        }
        // Fast structural head pre-check: `resolve_type(impl_target)` can only equal
        // `concrete_ty` when the outermost non-path syntactic shape matches exactly.
        match (&impl_target.kind, self.types.get(concrete_ty)) {
            (TypeExprKind::Ref { mutable: m1, .. }, TypeKind::Ref { mutable: m2, .. })
                if m1 == m2 => {}
            (TypeExprKind::Ref { .. }, _) => return None,
            (TypeExprKind::Ptr { mutable: m1, .. }, TypeKind::Ptr { mutable: m2, .. })
                if m1 == m2 => {}
            (TypeExprKind::Ptr { .. }, _) => return None,
            (TypeExprKind::Slice(_), TypeKind::Slice(_)) => {}
            (TypeExprKind::Slice(_), _) => return None,
            (TypeExprKind::Array(..), TypeKind::Array { .. }) => {}
            (TypeExprKind::Array(..), _) => return None,
            (TypeExprKind::Tuple(es), TypeKind::Unit) if es.is_empty() => {}
            (TypeExprKind::Tuple(es), TypeKind::Tuple(t)) if es.len() == t.elems.len() => {}
            (TypeExprKind::Tuple(_), _) => return None,
            (TypeExprKind::FnPtr(_), TypeKind::FnPtr(_)) => {}
            (TypeExprKind::FnPtr(_), _) => return None,
            (TypeExprKind::DynTrait(_), TypeKind::DynTrait(_)) => {}
            (TypeExprKind::DynTrait(_), _) => return None,
            (TypeExprKind::Never, TypeKind::Never) => {}
            (TypeExprKind::Never, _) => return None,
            _ => {}
        }
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        let outer_subst_stack = core::mem::take(&mut self.subst_stack);
        self.unify_type_expr(
            impl_target,
            concrete_ty,
            impl_generics,
            &mut inf_types,
            &mut inf_consts,
            impl_mod,
            None,
        );
        for (ga, &aty) in trait_args.iter().zip(trait_arg_tys.iter()) {
            if let GenericArg::Type(te) = ga {
                self.unify_type_expr(
                    te,
                    aty,
                    impl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    impl_mod,
                    None,
                );
            }
        }
        self.subst_stack = outer_subst_stack;
        // When no explicit trait args were given, fill any still-unbound impl generic
        // params from defaulted trait parameters (e.g. `SimpleVmbusDevice<M = GpadlRingMem>`).
        if trait_arg_tys.is_empty()
            && !trait_args.is_empty()
            && let Some(tid) = trait_id
        {
            let tgens = self.traits[tid.0 as usize].decl.generics.clone();
            let tmod = self.traits[tid.0 as usize].mod_id;
            for (ga, tgp) in trait_args.iter().zip(tgens.iter()) {
                if let (GenericArg::Type(te), GenericParam::Type(__tp)) = (ga, tgp)
                    && let TypeGenericParam {
                        default: Some(def_te),
                        ..
                    } = __tp.as_ref()
                    && let Ok(def_ty) = self.resolve_type(def_te, tmod, Some(concrete_ty))
                {
                    self.unify_type_expr(
                        te,
                        def_ty,
                        impl_generics,
                        &mut inf_types,
                        &mut inf_consts,
                        impl_mod,
                        None,
                    );
                }
            }
        }
        for gp in impl_generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    fn_bound: Some(fb),
                    ..
                } = __tp.as_ref()
                && let Some(&fty) = inf_types.get(name)
            {
                self.unify_fn_bound(
                    fb,
                    fty,
                    impl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    impl_mod,
                    Some(concrete_ty),
                );
            }
        }
        for (lhs_te, tpath, targs) in where_trait_bounds {
            if tpath.len() == 1
                && tpath[0] == "__fn_bound"
                && let TypeExprKind::Path { segs, args } = &lhs_te.kind
                && segs.len() == 1
                && args.is_empty()
                && let Some(&fty) = inf_types.get(&segs[0])
                && let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::ImplFn(fb),
                    ..
                })) = targs.first()
            {
                self.unify_fn_bound(
                    fb,
                    fty,
                    impl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    impl_mod,
                    Some(concrete_ty),
                );
            }
        }
        self.deduce_assoc_bounds(impl_generics, impl_mod, &mut inf_types, &mut inf_consts);
        if !where_assoc_bounds.is_empty() && self.deduce_assoc_depth < 8 {
            self.deduce_assoc_depth += 1;
            for _ in 0..4 {
                let before = inf_types.len() + inf_consts.len();
                for (lhs_te, tpath, assoc_name, assoc_te) in where_assoc_bounds {
                    let req_tid = self.resolve_trait_path(tpath, impl_mod);
                    let saved = core::mem::take(&mut self.subst_stack);
                    self.subst_stack.push(SubstEnv {
                        types: inf_types.clone(),
                        consts: inf_consts.clone(),
                        ..SubstEnv::default()
                    });
                    let lhs_ty_opt = self.resolve_type(lhs_te, impl_mod, Some(concrete_ty)).ok();
                    let mut resolved_targs = Vec::new();
                    if let Some(lhs_ty) = lhs_ty_opt {
                        for (wt_lhs, wt_path, wt_args) in where_trait_bounds {
                            if wt_args.is_empty() {
                                continue;
                            }
                            let wt_tid = self.resolve_trait_path(wt_path, impl_mod);
                            if (wt_path == tpath || (req_tid.is_some() && wt_tid == req_tid))
                                && self.resolve_type(wt_lhs, impl_mod, Some(concrete_ty)).ok()
                                    == Some(lhs_ty)
                            {
                                let mut cur_args = Vec::new();
                                let mut all_ok = true;
                                for ga in wt_args {
                                    if let GenericArg::Type(te) = ga {
                                        if let Ok(t) =
                                            self.resolve_type(te, impl_mod, Some(concrete_ty))
                                        {
                                            cur_args.push(t);
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                }
                                if all_ok && !cur_args.is_empty() {
                                    resolved_targs = cur_args;
                                    break;
                                }
                            }
                        }
                    }
                    self.subst_stack = saved;
                    let Some(lhs_ty) = lhs_ty_opt else {
                        continue;
                    };
                    let actual_assoc = if !resolved_targs.is_empty() {
                        self.resolve_assoc_type_with_args(
                            lhs_ty,
                            req_tid,
                            &resolved_targs,
                            assoc_name,
                            &[],
                            impl_mod,
                            Some(concrete_ty),
                            Span::default(),
                        )
                    } else {
                        self.resolve_assoc_type(lhs_ty, req_tid, assoc_name)
                    };
                    if let Some(actual_assoc) = actual_assoc {
                        self.unify_type_expr(
                            assoc_te,
                            actual_assoc,
                            impl_generics,
                            &mut inf_types,
                            &mut inf_consts,
                            impl_mod,
                            Some(concrete_ty),
                        );
                    }
                }
                if inf_types.len() + inf_consts.len() == before {
                    break;
                }
            }
            self.deduce_assoc_depth -= 1;
        }
        self.deduce_where_trait_bound_args(
            impl_generics,
            where_trait_bounds,
            impl_mod,
            Some(concrete_ty),
            &mut inf_types,
            &mut inf_consts,
        );
        let mut subst = SubstEnv::default();
        for gp in impl_generics {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam {
                        name, trait_bounds, ..
                    } = __tp.as_ref();
                    if let Some(&tid) = inf_types.get(name) {
                        if self.types.is_unsized(tid) {
                            let allows_unsized = trait_bounds
                                .iter()
                                .any(|b| b.last().map(String::as_str) == Some("?Sized"))
                                || where_trait_bounds.iter().any(|(lhs, tp, _)| {
                                    tp.last().map(String::as_str) == Some("?Sized")
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1
                                                    && args.is_empty()
                                                    && &segs[0] == name
                                        )
                                });
                            if !allows_unsized {
                                return None;
                            }
                        }
                        subst.types.insert(name.clone(), tid);
                    } else if !allow_unbound_trait_params {
                        return None;
                    }
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                    if let Some(&(val, _)) = inf_consts.get(name) {
                        self.push_subst(subst.clone());
                        let cty = self.resolve_type(ty, impl_mod, None).ok();
                        self.pop_subst();
                        subst.consts.insert(name.clone(), (val, cty?));
                    } else if trait_arg_tys.len() < trait_args.len()
                        && trait_args.iter().any(|ga| match ga {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) => segs.len() == 1 && segs[0] == *name && args.is_empty(),
                            GenericArg::Const(Expr {
                                kind: ExprKind::Path { segs, .. },
                                ..
                            }) => segs.len() == 1 && segs[0] == *name,
                            _ => false,
                        })
                    {
                        self.push_subst(subst.clone());
                        let cty = self.resolve_type(ty, impl_mod, None).ok();
                        self.pop_subst();
                        subst.consts.insert(name.clone(), (0, cty?));
                    } else if !allow_unbound_trait_params {
                        return None;
                    }
                }
            }
        }
        let saved_stack = core::mem::take(&mut self.subst_stack);
        self.subst_stack.push(subst.clone());
        let mut tba_changed = false;
        for gp in impl_generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam {
                    name,
                    trait_bound_args,
                    ..
                } = __tp.as_ref()
                && subst.types.contains_key(name)
            {
                for (tpath, targs) in trait_bound_args {
                    if targs.is_empty() {
                        continue;
                    }
                    let Some(btid) = self.resolve_trait_path(tpath, impl_mod) else {
                        continue;
                    };
                    let mut rargs = Vec::with_capacity(targs.len());
                    let mut all_ok = true;
                    for ga in targs {
                        if let GenericArg::Type(te) = ga {
                            if let Ok(rt) = self.resolve_type(te, impl_mod, Some(concrete_ty)) {
                                rargs.push(rt);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                    }
                    if all_ok && !rargs.is_empty() {
                        subst
                            .trait_bound_args
                            .entry(name.clone())
                            .or_default()
                            .push((btid, rargs));
                        tba_changed = true;
                    }
                }
            }
        }
        for (lhs_te, tpath, targs) in where_trait_bounds {
            if targs.is_empty() || (tpath.len() == 1 && tpath[0] == "__fn_bound") {
                continue;
            }
            let TypeExprKind::Path { segs, args } = &lhs_te.kind else {
                continue;
            };
            if segs.len() != 1 || !args.is_empty() || !subst.types.contains_key(&segs[0]) {
                continue;
            }
            let Some(btid) = self.resolve_trait_path(tpath, impl_mod) else {
                continue;
            };
            let mut rargs = Vec::with_capacity(targs.len());
            let mut all_ok = true;
            for ga in targs {
                if let GenericArg::Type(te) = ga {
                    if let Ok(rt) = self.resolve_type(te, impl_mod, Some(concrete_ty)) {
                        rargs.push(rt);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok && !rargs.is_empty() {
                subst
                    .trait_bound_args
                    .entry(segs[0].clone())
                    .or_default()
                    .push((btid, rargs));
                tba_changed = true;
            }
        }
        if tba_changed {
            self.subst_stack[0] = subst.clone();
        }
        let resolved = self.resolve_type(impl_target, impl_mod, None).ok();
        let mut args_ok = true;
        if !trait_arg_tys.is_empty() {
            for (i, &aty) in trait_arg_tys.iter().enumerate() {
                if let Some(ga) = trait_args.get(i) {
                    if let GenericArg::Type(te) = ga
                        && self.resolve_type(te, impl_mod, Some(concrete_ty)).ok() != Some(aty)
                    {
                        args_ok = false;
                        break;
                    }
                } else if let Some(tid) = trait_id
                    && let Some(GenericParam::Type(__tp)) =
                        self.traits[tid.0 as usize].decl.generics.get(i).cloned()
                    && let TypeGenericParam {
                        default: Some(def_te),
                        ..
                    } = __tp.as_ref()
                {
                    let tmod = self.traits[tid.0 as usize].mod_id;
                    if self.resolve_type(def_te, tmod, Some(concrete_ty)).ok() != Some(aty) {
                        args_ok = false;
                        break;
                    }
                } else {
                    args_ok = false;
                    break;
                }
            }
        }
        self.subst_stack = saved_stack;
        if resolved == Some(concrete_ty) && args_ok {
            Some(subst)
        } else {
            None
        }
    }
}
