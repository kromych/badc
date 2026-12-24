//! Trait-object supertrait collection, vtable slot layout, and closure/fnptr shims.

use super::*;

impl Sema {
    pub(crate) fn collect_supertraits(&self, tid: TraitId) -> Vec<TraitId> {
        let mut out = Vec::new();
        self.collect_supertraits_rec(tid, &mut out, 0);
        out
    }

    pub(super) fn collect_supertraits_rec(
        &self,
        tid: TraitId,
        out: &mut Vec<TraitId>,
        depth: usize,
    ) {
        if depth > 16 || out.contains(&tid) || (tid.0 as usize) >= self.traits.len() {
            return;
        }
        let tr = &self.traits[tid.0 as usize];
        let mod_id = tr.mod_id;
        let supers = tr.decl.supertraits.clone();
        for sp in &supers {
            if let Some(stid) = self.resolve_trait_path(sp, mod_id) {
                self.collect_supertraits_rec(stid, out, depth + 1);
            }
        }
        if !out.contains(&tid) {
            out.push(tid);
        }
    }

    /// Whether `tid` is an auto trait or one of the `marker` module, which the compiler
    /// implements.
    pub(crate) fn is_marker_trait(&self, tid: TraitId) -> bool {
        let tr = &self.traits[tid.0 as usize];
        let core = self.core_mod_id.map(|m| &self.modules[m].submodules);
        tr.decl.is_auto || core.is_some_and(|m| m.get("marker") == Some(&tr.mod_id))
    }

    /// Whether `tid` is one of the traits of callable types.
    pub(crate) fn is_callable_trait(&self, tid: TraitId) -> bool {
        const NAMES: [&str; 6] = [
            "Fn",
            "FnMut",
            "FnOnce",
            "AsyncFn",
            "AsyncFnMut",
            "AsyncFnOnce",
        ];
        let is = |name: &&str| self.core_trait_id("ops", name) == Some(tid);
        NAMES.iter().any(is)
    }

    pub(crate) fn declares_assoc_type(&self, tid: TraitId, assoc: &str) -> bool {
        let items = self.traits.get(tid.0 as usize).map(|tr| &tr.decl.items[..]);
        items
            .unwrap_or_default()
            .iter()
            .any(|it| matches!(it, TraitItem::Type { name, .. } if name == assoc))
    }

    /// Deterministic vtable method slot list for a `dyn Trait` type.
    /// Supertrait methods come first so single-inheritance upcasts share the vtable prefix.
    pub(crate) fn dyn_vtable_slots(&self, dyn_ty: TypeId) -> Vec<VtableSlot> {
        let TypeKind::DynTrait(dt) = self.types.get(dyn_ty).clone() else {
            return Vec::new();
        };
        if dt.fn_sig.is_some() {
            return vec![(None, String::from("call"), None)];
        }
        if dt.trait_id >= self.traits.len() {
            return Vec::new();
        }
        let mut slots = Vec::new();
        let supertraits = self.collect_supertraits(TraitId(dt.trait_id as u32));
        for &tid in &supertraits {
            let tr = &self.traits[tid.0 as usize];
            for it in &tr.decl.items {
                if let TraitItem::Fn(f) = it
                    && is_dyn_dispatchable_method(f)
                {
                    slots.push((Some(tid), f.name.clone(), Some((f.clone(), tr.mod_id))));
                }
            }
        }
        if supertraits.iter().any(|&tid| {
            self.traits[tid.0 as usize]
                .decl
                .supertrait_fn_bound
                .is_some()
        }) {
            slots.push((None, String::from("call"), None));
        }
        slots
    }

    pub(crate) fn dyn_trait_supertrait_fn_sig(
        &mut self,
        dyn_ty: TypeId,
    ) -> Option<(Vec<TypeId>, TypeId, bool)> {
        let TypeKind::DynTrait(dt) = self.types.get(dyn_ty).clone() else {
            return None;
        };
        if dt.trait_id >= self.traits.len() {
            return None;
        }
        for tid in self.collect_supertraits(TraitId(dt.trait_id as u32)) {
            let (fb_opt, tr_mod, is_fn_once) = {
                let tr = &self.traits[tid.0 as usize];
                let fo = tr
                    .decl
                    .supertraits
                    .iter()
                    .any(|st| st.last().map(String::as_str) == Some("FnOnce"));
                (tr.decl.supertrait_fn_bound.clone(), tr.mod_id, fo)
            };
            let Some(fb) = fb_opt else {
                continue;
            };
            let mut fparams = Vec::with_capacity(fb.params.len());
            for pte in &fb.params {
                fparams.push(self.resolve_type(pte, tr_mod, None).ok()?);
            }
            let fret = match &fb.ret {
                Some(rte) => self.resolve_type(rte, tr_mod, None).ok()?,
                None => TY_UNIT,
            };
            return Some((fparams, fret, is_fn_once));
        }
        None
    }

    pub(crate) fn dyn_vtable_slots_for_trait(&self, tid: TraitId) -> Vec<VtableSlot> {
        if (tid.0 as usize) >= self.traits.len() {
            return Vec::new();
        }
        let mut slots = Vec::new();
        for stid in self.collect_supertraits(tid) {
            let tr = &self.traits[stid.0 as usize];
            for it in &tr.decl.items {
                if let TraitItem::Fn(f) = it
                    && is_dyn_dispatchable_method(f)
                {
                    slots.push((Some(stid), f.name.clone(), Some((f.clone(), tr.mod_id))));
                }
            }
        }
        slots
    }

    pub(crate) fn trait_slots_match_prefix(
        sub_slots: &[VtableSlot],
        super_slots: &[VtableSlot],
    ) -> bool {
        super_slots.len() <= sub_slots.len()
            && super_slots
                .iter()
                .zip(sub_slots.iter())
                .all(|((ta, na, _), (tb, nb, _))| ta == tb && na == nb)
    }

    /// Non-prefix (or multi-supertrait) supertraits whose vtable pointers are
    /// appended after method slots in `dyn Trait`'s vtable for trait upcasting.
    pub(crate) fn dyn_vtable_upcast_supertraits(&self, tid: TraitId) -> Vec<TraitId> {
        if (tid.0 as usize) >= self.traits.len() {
            return Vec::new();
        }
        let sub_slots = self.dyn_vtable_slots_for_trait(tid);
        let mut out = Vec::new();
        for stid in self.collect_supertraits(tid) {
            if stid == tid || (stid.0 as usize) >= self.traits.len() {
                continue;
            }
            let st_tr = &self.traits[stid.0 as usize];
            if st_tr
                .decl
                .generics
                .iter()
                .any(|g| matches!(g, GenericParam::Type(_) | GenericParam::Const(_)))
            {
                continue;
            }
            let super_slots = self.dyn_vtable_slots_for_trait(stid);
            if super_slots.is_empty() {
                continue;
            }
            let prefix_ok = Self::trait_slots_match_prefix(&sub_slots, &super_slots)
                && self.dyn_vtable_upcast_supertraits(stid).is_empty();
            if !prefix_ok {
                out.push(stid);
            }
        }
        out
    }

    /// Word index in `sub_dyn`'s vtable holding the pointer to `super_dyn`'s vtable,
    /// or `None` if `sub_dyn` does not have an embedded upcast slot for `super_dyn`.
    pub(crate) fn dyn_upcast_vtable_slot(
        &self,
        sub_dyn: TypeId,
        super_dyn: TypeId,
    ) -> Option<usize> {
        let (TypeKind::DynTrait(sdt), TypeKind::DynTrait(tdt)) = (
            self.types.get(sub_dyn).clone(),
            self.types.get(super_dyn).clone(),
        ) else {
            return None;
        };
        if sdt.fn_sig.is_some()
            || tdt.fn_sig.is_some()
            || sdt.trait_id >= self.traits.len()
            || tdt.trait_id >= self.traits.len()
        {
            return None;
        }
        let sub_tid = TraitId(sdt.trait_id as u32);
        let super_tid = TraitId(tdt.trait_id as u32);
        let upcasts = self.dyn_vtable_upcast_supertraits(sub_tid);
        let pos = upcasts.iter().position(|&id| id == super_tid)?;
        let method_count = self.dyn_vtable_slots(sub_dyn).len();
        Some(3 + method_count + pos)
    }

    pub(crate) fn dyn_trait_subst(&self, dt: &DynTraitType) -> SubstEnv {
        let mut subst = SubstEnv::default();
        if dt.trait_id < self.traits.len() {
            let tgenerics = &self.traits[dt.trait_id].decl.generics;
            let mut ti = 0usize;
            for gp in tgenerics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                    && let Some(&tid) = dt.type_args.get(ti)
                {
                    subst.types.insert(name.clone(), tid);
                    ti += 1;
                }
            }
        }
        subst
    }

    pub(crate) fn dyn_trait_subst_for_slot(
        &mut self,
        dt: &DynTraitType,
        slot_trait: Option<TraitId>,
    ) -> SubstEnv {
        let mut subst = self.dyn_trait_subst(dt);
        let Some(target_tid) = slot_trait else {
            return subst;
        };
        if dt.trait_id >= self.traits.len() || target_tid.0 as usize == dt.trait_id {
            return subst;
        }
        // Walk supertrait chains from `dt.trait_id` to `target_tid`, propagating generic args.
        let mut queue: Vec<(TraitId, SubstEnv)> =
            vec![(TraitId(dt.trait_id as u32), subst.clone())];
        let mut visited: Vec<TraitId> = vec![TraitId(dt.trait_id as u32)];
        while let Some((cur_tid, cur_subst)) = queue.pop() {
            let (cur_mod, sb_args) = {
                let tr = &self.traits[cur_tid.0 as usize];
                (tr.mod_id, tr.decl.supertrait_bound_args.clone())
            };
            for (spath, sargs) in sb_args {
                let Some(stid) = self.resolve_trait_path(&spath, cur_mod) else {
                    continue;
                };
                if visited.contains(&stid) {
                    continue;
                }
                let s_generics = self.traits[stid.0 as usize].decl.generics.clone();
                let mut next_subst = SubstEnv::default();
                self.push_subst(cur_subst.clone());
                let mut ai = 0usize;
                for gp in &s_generics {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                    {
                        if let Some(GenericArg::Type(ate)) = sargs.get(ai)
                            && let Ok(resolved) = self.resolve_type(ate, cur_mod, None)
                        {
                            next_subst.types.insert(name.clone(), resolved);
                        }
                        ai += 1;
                    }
                }
                self.pop_subst();
                if stid == target_tid {
                    for (k, v) in next_subst.types {
                        subst.types.insert(k, v);
                    }
                    return subst;
                }
                visited.push(stid);
                queue.push((stid, next_subst));
            }
        }
        subst
    }

    /// Build or fetch the static vtable for `(concrete_ty, dyn_ty)`.
    pub(crate) fn get_or_create_vtable(
        &mut self,
        concrete_ty: TypeId,
        dyn_ty: TypeId,
        span: Span,
    ) -> Result<VtableId, RustError> {
        if let Some(&vid) = self.vtable_cache.get(&(concrete_ty, dyn_ty)) {
            return Ok(vid);
        }
        if !self.vtable_in_progress.insert((concrete_ty, dyn_ty)) {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "cyclic supertrait vtable construction for `{}` as `{}`",
                    self.types.type_name(concrete_ty),
                    self.types.type_name(dyn_ty)
                ),
            ));
        }
        let res = self.get_or_create_vtable_inner(concrete_ty, dyn_ty, span);
        self.vtable_in_progress.remove(&(concrete_ty, dyn_ty));
        res
    }

    pub(super) fn get_or_create_vtable_inner(
        &mut self,
        concrete_ty: TypeId,
        dyn_ty: TypeId,
        span: Span,
    ) -> Result<VtableId, RustError> {
        let TypeKind::DynTrait(dt) = self.types.get(dyn_ty).clone() else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "expected `dyn Trait`, found `{}`",
                    self.types.type_name(dyn_ty)
                ),
            ));
        };
        let mut methods: Vec<Option<FnId>> = Vec::new();
        if let Some((ref fparams, fret)) = dt.fn_sig {
            let is_fn_once = dt.name.rsplit("::").next() == Some("FnOnce");
            let peeled_fnptr = {
                let mut cur = concrete_ty;
                while let TypeKind::Ref { inner, .. } = *self.types.get(cur) {
                    cur = inner;
                }
                if let TypeKind::FnPtr(fp) = self.types.get(cur).clone() {
                    Some(fp)
                } else {
                    None
                }
            };
            if let Some(cinfo) = self.closures.get(&concrete_ty).cloned() {
                let params_match = cinfo.params.len() == fparams.len()
                    && cinfo.params.iter().zip(fparams.iter()).enumerate().all(
                        |(pi, (&cp, &fp))| {
                            cp == fp
                                || (pi < 64
                                    && (cinfo.wildcard_ref_param_mask & (1u64 << pi)) != 0
                                    && matches!(
                                        (self.types.get(cp), self.types.get(fp)),
                                        (
                                            TypeKind::Ref { mutable: cm, inner: ci },
                                            TypeKind::Ref { mutable: fm, inner: fi },
                                        ) if *cm == *fm
                                            && *ci == TY_UNIT
                                            && !self.types.is_unsized(*fi)
                                    ))
                        },
                    );
                if !params_match || cinfo.ret != fret {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "closure signature does not match `{}`",
                            self.types.type_name(dyn_ty)
                        ),
                    ));
                }
                if is_fn_once || cinfo.consumes_env {
                    let shim =
                        self.get_or_create_byval_closure_vtable_shim(&cinfo, is_fn_once, span);
                    methods.push(Some(shim));
                } else {
                    methods.push(Some(cinfo.call_fn));
                }
            } else if let Some(fp) = peeled_fnptr {
                if fp.params != *fparams || fp.ret != fret {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "function pointer signature does not match `{}`",
                            self.types.type_name(dyn_ty)
                        ),
                    ));
                }
                let shim = self.get_or_create_fnptr_vtable_shim(concrete_ty, &fp, is_fn_once, span);
                methods.push(Some(shim));
            } else if let Some(box_in) = self.box_inner_ty(concrete_ty)
                && let TypeKind::DynTrait(inner_dt) = self.types.get(box_in).clone()
                && let Some((ref inner_params, inner_ret)) = inner_dt.fn_sig
                && inner_params == fparams
                && inner_ret == fret
            {
                let inner_is_fn_once = inner_dt.name.rsplit("::").next() == Some("FnOnce");
                let shim = self.get_or_create_box_dyn_fn_vtable_shim(
                    concrete_ty,
                    box_in,
                    inner_is_fn_once,
                    fparams,
                    fret,
                    is_fn_once,
                    span,
                );
                methods.push(Some(shim));
            } else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "`{}` does not implement `{}`",
                        self.types.type_name(concrete_ty),
                        self.types.type_name(dyn_ty)
                    ),
                ));
            }
        } else if dt.trait_id < self.traits.len() {
            let slots = self.dyn_vtable_slots(dyn_ty);
            for (slot_tid, mname, _) in slots {
                if slot_tid.is_none()
                    && mname == "call"
                    && let Some((fparams, fret, is_fn_once)) =
                        self.dyn_trait_supertrait_fn_sig(dyn_ty)
                {
                    if let Some(cinfo) = self.closures.get(&concrete_ty).cloned() {
                        let params_match = cinfo.params.len() == fparams.len()
                            && cinfo.params.iter().zip(fparams.iter()).enumerate().all(
                                |(pi, (&cp, &fp))| {
                                    cp == fp
                                        || (pi < 64
                                            && (cinfo.wildcard_ref_param_mask & (1u64 << pi)) != 0
                                            && matches!(
                                                (self.types.get(cp), self.types.get(fp)),
                                                (
                                                    TypeKind::Ref { mutable: cm, inner: ci },
                                                    TypeKind::Ref { mutable: fm, inner: fi },
                                                ) if *cm == *fm
                                                    && *ci == TY_UNIT
                                                    && !self.types.is_unsized(*fi)
                                            ))
                                },
                            );
                        if !params_match || cinfo.ret != fret {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "closure signature does not match `{}`",
                                    self.types.type_name(dyn_ty)
                                ),
                            ));
                        }
                        if is_fn_once || cinfo.consumes_env {
                            let shim = self
                                .get_or_create_byval_closure_vtable_shim(&cinfo, is_fn_once, span);
                            methods.push(Some(shim));
                        } else {
                            methods.push(Some(cinfo.call_fn));
                        }
                        continue;
                    }
                    let peeled_fp = {
                        let mut cur = concrete_ty;
                        while let TypeKind::Ref { inner, .. } = *self.types.get(cur) {
                            cur = inner;
                        }
                        if let TypeKind::FnPtr(fp) = self.types.get(cur).clone() {
                            Some(fp)
                        } else {
                            None
                        }
                    };
                    if let Some(fp) = peeled_fp {
                        if fp.params != fparams || fp.ret != fret {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "function pointer signature does not match `{}`",
                                    self.types.type_name(dyn_ty)
                                ),
                            ));
                        }
                        let shim = self.get_or_create_fnptr_vtable_shim(
                            concrete_ty,
                            &fp,
                            is_fn_once,
                            span,
                        );
                        methods.push(Some(shim));
                        continue;
                    }
                    if let Some(box_in) = self.box_inner_ty(concrete_ty)
                        && let TypeKind::DynTrait(inner_dt) = self.types.get(box_in).clone()
                        && let Some((ref inner_params, inner_ret)) = inner_dt.fn_sig
                        && *inner_params == fparams
                        && inner_ret == fret
                    {
                        let inner_is_fn_once = inner_dt.name.rsplit("::").next() == Some("FnOnce");
                        let shim = self.get_or_create_box_dyn_fn_vtable_shim(
                            concrete_ty,
                            box_in,
                            inner_is_fn_once,
                            &fparams,
                            fret,
                            is_fn_once,
                            span,
                        );
                        methods.push(Some(shim));
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "`{}` does not implement `{}`",
                            self.types.type_name(concrete_ty),
                            self.types.type_name(dyn_ty)
                        ),
                    ));
                }
                if let Some(stid) = slot_tid
                    && let Some(&fid) = self.local_trait_impl_methods.get(&LocalTraitMethodRef(
                        concrete_ty,
                        stid,
                        &mname,
                    ))
                {
                    methods.push(Some(fid));
                    continue;
                }
                let slot_trait_args: Vec<TypeId> = if let Some(stid) = slot_tid
                    && !dt.type_args.is_empty()
                {
                    if stid == TraitId(dt.trait_id as u32) {
                        dt.type_args.clone()
                    } else if dt.trait_id < self.traits.len() {
                        self.expand_supertrait_bound_args_for_self(
                            TraitId(dt.trait_id as u32),
                            &dt.type_args,
                            Some(concrete_ty),
                        )
                        .into_iter()
                        .find_map(|(t, a)| (t == stid && !a.is_empty()).then_some(a))
                        .unwrap_or_default()
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };
                let found = if !slot_trait_args.is_empty() {
                    self.find_trait_impl_method_with_trait_args(
                        concrete_ty,
                        &mname,
                        slot_tid,
                        &slot_trait_args,
                    )
                    .or_else(|| self.find_trait_impl_method(concrete_ty, &mname, slot_tid))
                } else {
                    self.find_trait_impl_method(concrete_ty, &mname, slot_tid)
                };
                let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found else {
                    if matches!(self.types.get(concrete_ty), TypeKind::FnPtr(_))
                        && (slot_tid == self.core_trait_id("fmt", "Debug")
                            || slot_tid == self.core_trait_id("fmt", "Pointer"))
                        && let Some(cm) = self.core_mod_id
                        && let Some(&fmt_mod) = self.modules[cm].submodules.get("fmt")
                        && let Some(&fid) = self.modules[fmt_mod].fns.get("__fn_ptr_debug_fmt")
                    {
                        methods.push(Some(fid));
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "`{}` does not implement `{}` (missing method `{mname}`)",
                            self.types.type_name(concrete_ty),
                            self.types.type_name(dyn_ty)
                        ),
                    ));
                };
                let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                let mut mono_args = Vec::with_capacity(impl_generics.len());
                for gp in &impl_generics {
                    match gp {
                        GenericParam::Type(__tp) => {
                            let TypeGenericParam { name, .. } = __tp.as_ref();
                            if let Some(&tid) = impl_subst.types.get(name) {
                                mono_args.push(MonoArg::Type(tid));
                            }
                        }
                        GenericParam::Const(__cp) => {
                            let ConstGenericParam { name, .. } = __cp.as_ref();
                            if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                mono_args.push(MonoArg::Const(val));
                            }
                        }
                    }
                }
                let fid = self.instantiate_mono_fn(
                    MonoFnKey::TraitMethod {
                        impl_idx,
                        method_name: mname,
                    },
                    mono_args,
                    fn_mod,
                    fn_file,
                    Some(concrete_ty),
                    &fdecl,
                    &fattrs,
                    impl_subst,
                    span,
                )?;
                methods.push(Some(fid));
            }
        }
        let mut super_vtables: Vec<Option<VtableId>> = Vec::new();
        if dt.fn_sig.is_none() && dt.trait_id < self.traits.len() {
            let upcast_tids = self.dyn_vtable_upcast_supertraits(TraitId(dt.trait_id as u32));
            let expanded_supers = if !dt.type_args.is_empty() {
                self.expand_supertrait_bound_args_for_self(
                    TraitId(dt.trait_id as u32),
                    &dt.type_args,
                    Some(concrete_ty),
                )
            } else {
                Vec::new()
            };
            for stid in upcast_tids {
                let sname = self.traits[stid.0 as usize].decl.name.clone();
                let st_args = expanded_supers
                    .iter()
                    .find_map(|(t, a)| (*t == stid && !a.is_empty()).then(|| a.clone()))
                    .unwrap_or_default();
                let super_dyn_ty = self.types.intern_dyn_trait(DynTraitType {
                    trait_id: stid.0 as usize,
                    name: sname,
                    type_args: st_args,
                    assoc_bindings: Vec::new(),
                    fn_sig: None,
                });
                let svid = self
                    .get_or_create_vtable(concrete_ty, super_dyn_ty, span)
                    .ok();
                super_vtables.push(svid);
            }
        }
        let vid = VtableId(self.vtables.len() as u32);
        let size = self.types.size_of(concrete_ty);
        let align = self.types.align_of(concrete_ty).max(1);
        self.vtables.push(HirVtable {
            id: vid,
            drop_fn: None,
            size,
            align,
            methods,
            super_vtables,
        });
        self.vtable_concrete_tys.push(concrete_ty);
        self.vtable_cache.insert((concrete_ty, dyn_ty), vid);
        Ok(vid)
    }

    pub(super) fn get_or_create_byval_closure_vtable_shim(
        &mut self,
        cinfo: &ClosureInfo,
        is_fn_once: bool,
        span: Span,
    ) -> FnId {
        if let Some(&fid) = self.fn_ptr_vtable_shims.get(&(cinfo.env_ty, is_fn_once)) {
            return fid;
        }
        let env_ptr_ty = self.types.intern_ptr(true, cinfo.env_ty);
        let box_ty = if is_fn_once && let Some(box_gid) = self.core_box_gid() {
            self.instantiate_generic_type_mono(box_gid, vec![MonoArg::Type(cinfo.env_ty)], span)
                .ok()
        } else {
            None
        };
        let fid = FnId(self.fn_sigs.len() as u32);
        let recv_ty = box_ty.unwrap_or(env_ptr_ty);
        let mut sig_params = Vec::with_capacity(1 + cinfo.params.len());
        sig_params.push(recv_ty);
        sig_params.extend_from_slice(&cinfo.params);
        let name = if is_fn_once {
            format!("__dyn_fnonce_shim_{}", fid.0)
        } else {
            format!("__dyn_closure_shim_{}", fid.0)
        };
        self.fn_sigs.push(super::super::FnSig {
            name: name.clone(),
            link_name: name.clone(),
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: sig_params.clone(),
            ret: cinfo.ret,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        let mut locals = Vec::with_capacity(sig_params.len());
        let mut fn_params = Vec::with_capacity(sig_params.len());
        let mut call_args = Vec::with_capacity(1 + cinfo.params.len());
        let ptr_expr = if box_ty.is_some() {
            HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(HirExpr {
                        kind: HirExprKind::Local(LocalId(0)),
                        ty: recv_ty,
                        span,
                    }),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: env_ptr_ty,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Local(LocalId(0)),
                ty: env_ptr_ty,
                span,
            }
        };
        if cinfo.consumes_env {
            call_args.push(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(ptr_expr),
                },
                ty: cinfo.env_ty,
                span,
            });
        } else {
            let call_recv_ty = self.fn_sigs[cinfo.call_fn.0 as usize]
                .params
                .first()
                .copied()
                .unwrap_or(env_ptr_ty);
            call_args.push(HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(ptr_expr),
                },
                ty: call_recv_ty,
                span,
            });
        }
        for (i, &pty) in sig_params.iter().enumerate() {
            let lid = LocalId(i as u32);
            locals.push(HirLocal {
                id: lid,
                name: format!("__p{i}"),
                ty: pty,
                is_mut: false,
                is_param: true,
                is_super: false,
                span,
            });
            fn_params.push((lid, pty));
            if i > 0 {
                call_args.push(HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: pty,
                    span,
                });
            }
        }
        let call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: cinfo.call_fn,
                args: call_args,
            },
            ty: cinfo.ret,
            span,
        };
        self.completed_hir_fns.push(HirFn {
            id: fid,
            name: name.clone(),
            link_name: name,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: fn_params,
            ret: cinfo.ret,
            locals,
            body: HirBlock {
                stmts: Vec::new(),
                tail: Some(Box::new(call)),
                ty: cinfo.ret,
                span,
            },
            async_meta: None,
            file: FileId(0),
            span,
        });
        self.fn_ptr_vtable_shims
            .insert((cinfo.env_ty, is_fn_once), fid);
        fid
    }

    pub(super) fn get_or_create_fnptr_vtable_shim(
        &mut self,
        fnptr_ty: TypeId,
        fp: &FnPtrType,
        is_fn_once: bool,
        span: Span,
    ) -> FnId {
        if let Some(&fid) = self.fn_ptr_vtable_shims.get(&(fnptr_ty, is_fn_once)) {
            return fid;
        }
        let env_ptr_ty = self.types.intern_ptr(false, fnptr_ty);
        let box_ty = if is_fn_once && let Some(box_gid) = self.core_box_gid() {
            self.instantiate_generic_type_mono(box_gid, vec![MonoArg::Type(fnptr_ty)], span)
                .ok()
        } else {
            None
        };
        let fid = FnId(self.fn_sigs.len() as u32);
        let recv_ty = box_ty.unwrap_or(env_ptr_ty);
        let mut sig_params = Vec::with_capacity(1 + fp.params.len());
        sig_params.push(recv_ty);
        sig_params.extend_from_slice(&fp.params);
        let name = if is_fn_once {
            format!("__dyn_fnptr_once_shim_{}", fid.0)
        } else {
            format!("__dyn_fnptr_shim_{}", fid.0)
        };
        self.fn_sigs.push(super::super::FnSig {
            name: name.clone(),
            link_name: name.clone(),
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: sig_params.clone(),
            ret: fp.ret,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        let mut locals = Vec::with_capacity(sig_params.len());
        let mut fn_params = Vec::with_capacity(sig_params.len());
        let mut call_args = Vec::with_capacity(fp.params.len());
        for (i, &pty) in sig_params.iter().enumerate() {
            let lid = LocalId(i as u32);
            locals.push(HirLocal {
                id: lid,
                name: format!("__p{i}"),
                ty: pty,
                is_mut: false,
                is_param: true,
                is_super: false,
                span,
            });
            fn_params.push((lid, pty));
            if i > 0 {
                call_args.push(HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: pty,
                    span,
                });
            }
        }
        let ptr_expr = if box_ty.is_some() {
            let mut_ptr_ty = self.types.intern_ptr(true, fnptr_ty);
            HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(HirExpr {
                        kind: HirExprKind::Local(LocalId(0)),
                        ty: recv_ty,
                        span,
                    }),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: mut_ptr_ty,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Local(LocalId(0)),
                ty: env_ptr_ty,
                span,
            }
        };
        let mut deref_fn = HirExpr {
            kind: HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: Box::new(ptr_expr),
            },
            ty: fnptr_ty,
            span,
        };
        while let TypeKind::Ref { inner, .. } = *self.types.get(deref_fn.ty) {
            deref_fn = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(deref_fn),
                },
                ty: inner,
                span,
            };
        }
        let call = HirExpr {
            kind: HirExprKind::CallIndirect(Box::new(HirCallIndirect {
                callee: Box::new(deref_fn),
                args: call_args,
            })),
            ty: fp.ret,
            span,
        };
        self.completed_hir_fns.push(HirFn {
            id: fid,
            name: name.clone(),
            link_name: name,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: fn_params,
            ret: fp.ret,
            locals,
            body: HirBlock {
                stmts: Vec::new(),
                tail: Some(Box::new(call)),
                ty: fp.ret,
                span,
            },
            async_meta: None,
            file: FileId(0),
            span,
        });
        self.fn_ptr_vtable_shims.insert((fnptr_ty, is_fn_once), fid);
        fid
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn get_or_create_box_dyn_fn_vtable_shim(
        &mut self,
        box_dyn_ty: TypeId,
        inner_dyn_ty: TypeId,
        inner_is_fn_once: bool,
        fparams: &[TypeId],
        fret: TypeId,
        outer_is_fn_once: bool,
        span: Span,
    ) -> FnId {
        if let Some(&fid) = self
            .fn_ptr_vtable_shims
            .get(&(box_dyn_ty, outer_is_fn_once))
        {
            return fid;
        }
        let env_ptr_ty = self.types.intern_ptr(false, box_dyn_ty);
        let outer_box_ty = if outer_is_fn_once && let Some(box_gid) = self.core_box_gid() {
            self.instantiate_generic_type_mono(box_gid, vec![MonoArg::Type(box_dyn_ty)], span)
                .ok()
        } else {
            None
        };
        let fid = FnId(self.fn_sigs.len() as u32);
        let recv_ty = outer_box_ty.unwrap_or(env_ptr_ty);
        let mut sig_params = Vec::with_capacity(1 + fparams.len());
        sig_params.push(recv_ty);
        sig_params.extend_from_slice(fparams);
        let name = if outer_is_fn_once {
            format!("__dyn_boxfn_once_shim_{}", fid.0)
        } else {
            format!("__dyn_boxfn_shim_{}", fid.0)
        };
        self.fn_sigs.push(super::super::FnSig {
            name: name.clone(),
            link_name: name.clone(),
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: sig_params.clone(),
            ret: fret,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        let mut locals = Vec::with_capacity(sig_params.len());
        let mut fn_params = Vec::with_capacity(sig_params.len());
        let mut call_args = Vec::with_capacity(fparams.len());
        for (i, &pty) in sig_params.iter().enumerate() {
            let lid = LocalId(i as u32);
            locals.push(HirLocal {
                id: lid,
                name: format!("__p{i}"),
                ty: pty,
                is_mut: false,
                is_param: true,
                is_super: false,
                span,
            });
            fn_params.push((lid, pty));
            if i > 0 {
                call_args.push(HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: pty,
                    span,
                });
            }
        }
        let ptr_expr = if outer_box_ty.is_some() {
            let mut_ptr_ty = self.types.intern_ptr(true, box_dyn_ty);
            HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(HirExpr {
                        kind: HirExprKind::Local(LocalId(0)),
                        ty: recv_ty,
                        span,
                    }),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: mut_ptr_ty,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Local(LocalId(0)),
                ty: env_ptr_ty,
                span,
            }
        };
        let box_val = HirExpr {
            kind: HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: Box::new(ptr_expr),
            },
            ty: box_dyn_ty,
            span,
        };
        let dyn_recv = if inner_is_fn_once {
            box_val
        } else {
            let mut_dyn_ptr = self.types.intern_ptr(true, inner_dyn_ty);
            let ref_dyn = self.types.intern_ref(false, inner_dyn_ty);
            let raw_field = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(box_val),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: mut_dyn_ptr,
                span,
            };
            HirExpr {
                kind: HirExprKind::Transmute(Box::new(raw_field)),
                ty: ref_dyn,
                span,
            }
        };
        let call = HirExpr {
            kind: HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
                receiver: Box::new(dyn_recv),
                slot: 0,
                args: call_args,
                self_param_ty: TY_USIZE,
                param_tys: fparams.to_vec(),
                ret_ty: fret,
            })),
            ty: fret,
            span,
        };
        self.completed_hir_fns.push(HirFn {
            id: fid,
            name: name.clone(),
            link_name: name,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params: fn_params,
            ret: fret,
            locals,
            body: HirBlock {
                stmts: Vec::new(),
                tail: Some(Box::new(call)),
                ty: fret,
                span,
            },
            async_meta: None,
            file: FileId(0),
            span,
        });
        self.fn_ptr_vtable_shims
            .insert((box_dyn_ty, outer_is_fn_once), fid);
        fid
    }
}

pub(crate) fn is_dyn_dispatchable_method(f: &FnDecl) -> bool {
    if !f.generics.is_empty() {
        return false;
    }
    let has_dyn_self = match f.params.first() {
        Some(FnParam::SelfParam { is_ref: true, .. }) => true,
        Some(FnParam::Typed {
            pat:
                Pat {
                    kind: PatKind::Ident { name, .. },
                    ..
                },
            ..
        }) => name == "self",
        _ => false,
    };
    if !has_dyn_self {
        return false;
    }
    let has_self_sized = f.where_trait_bounds.iter().any(|(lhs, bpath, _)| {
        matches!(
            &lhs.kind,
            TypeExprKind::Path { segs, args } if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
        ) && bpath.last().map(String::as_str) == Some("Sized")
    });
    if has_self_sized {
        return false;
    }
    if f.params.iter().skip(1).any(|p| match p {
        FnParam::Typed { ty, .. } => type_expr_mentions_bare_self(ty),
        _ => false,
    }) {
        return false;
    }
    if f.ret.as_ref().is_some_and(type_expr_mentions_bare_self) {
        return false;
    }
    true
}
