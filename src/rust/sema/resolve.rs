//! Type, path, and core-type resolution, enum layout calculation, and attribute
//! parsing helpers.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::const_eval::ConstVal;
use super::generics::*;
use super::{Sema, VariantSpec};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::token::IntSuffix;
use crate::rust::types::*;

impl Sema {
    pub(crate) fn int_suffix_to_type(&self, s: IntSuffix) -> TypeId {
        match s {
            IntSuffix::I8 => TY_I8,
            IntSuffix::I16 => TY_I16,
            IntSuffix::I32 => TY_I32,
            IntSuffix::I64 => TY_I64,
            IntSuffix::I128 => TY_I128,
            IntSuffix::Isize => TY_ISIZE,
            IntSuffix::U8 => TY_U8,
            IntSuffix::U16 => TY_U16,
            IntSuffix::U32 => TY_U32,
            IntSuffix::U64 => TY_U64,
            IntSuffix::U128 => TY_U128,
            IntSuffix::Usize => TY_USIZE,
        }
    }

    pub(crate) fn resolve_type(
        &mut self,
        ty: &TypeExpr,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<TypeId, RustError> {
        match &ty.kind {
            TypeExprKind::Never => Ok(TY_NEVER),
            TypeExprKind::Infer => Err(RustError::new(
                Phase::Sema,
                ty.span,
                "inferred type `_` is not allowed in this position",
            )),
            TypeExprKind::Tuple(elems) => {
                if elems.is_empty() {
                    return Ok(TY_UNIT);
                }
                let mut resolved = Vec::with_capacity(elems.len());
                for e in elems {
                    resolved.push(self.resolve_type(e, mod_id, self_ty)?);
                }
                Ok(self.types.intern_tuple(resolved))
            }
            TypeExprKind::Slice(elem) => {
                let et = self.resolve_type(elem, mod_id, self_ty)?;
                Ok(self.types.intern_slice(et))
            }
            TypeExprKind::Array(elem, len_expr) => {
                let et = self.resolve_type(elem, mod_id, self_ty)?;
                let (cv, _) = self.eval_const_expr(len_expr, Some(TY_USIZE), mod_id, self_ty)?;
                let n = cv.as_i128().ok_or_else(|| {
                    RustError::new(
                        Phase::Sema,
                        len_expr.span,
                        "array length must be an integer",
                    )
                })?;
                if n < 0 {
                    return Err(RustError::new(
                        Phase::Sema,
                        len_expr.span,
                        "array length cannot be negative",
                    ));
                }
                Ok(self.types.intern_array(et, n as u64))
            }
            TypeExprKind::Ptr { mutable, inner } => {
                let it = self.resolve_type(inner, mod_id, self_ty)?;
                Ok(self.types.intern_ptr(*mutable, it))
            }
            TypeExprKind::Ref { mutable, inner } => {
                let it = self.resolve_type(inner, mod_id, self_ty)?;
                Ok(self.types.intern_ref(*mutable, it))
            }
            TypeExprKind::FnPtr(__fp) => {
                let FnPtrTypeExpr {
                    params,
                    ret,
                    abi,
                    is_variadic,
                } = __fp.as_ref();
                let mut ptys = Vec::with_capacity(params.len());
                for p in params {
                    ptys.push(self.resolve_type(p, mod_id, self_ty)?);
                }
                let rty = match ret {
                    Some(r) => self.resolve_type(r, mod_id, self_ty)?,
                    None => TY_UNIT,
                };
                Ok(self.types.intern_fn_ptr(FnPtrType {
                    params: ptys,
                    ret: rty,
                    is_c_abi: is_c_abi(abi.as_deref()),
                    is_variadic: *is_variadic,
                }))
            }
            TypeExprKind::ImplFn(fb) if self.allow_tait => {
                let mut ptys = Vec::with_capacity(fb.params.len());
                for p in &fb.params {
                    ptys.push(self.resolve_type(p, mod_id, self_ty)?);
                }
                let rty = match &fb.ret {
                    Some(r) => self.resolve_type(r, mod_id, self_ty)?,
                    None => TY_UNIT,
                };
                let dyn_ty = self.types.intern_dyn_trait(DynTraitType {
                    trait_id: usize::MAX,
                    name: String::from("FnMut"),
                    type_args: Vec::new(),
                    assoc_bindings: Vec::new(),
                    fn_sig: Some((ptys, rty)),
                });
                let box_gid = self.core_box_gid().ok_or_else(|| {
                    RustError::new(Phase::Sema, ty.span, "core::boxed::Box not found for TAIT")
                })?;
                let box_ty = self.instantiate_generic_type_mono(
                    box_gid,
                    alloc::vec![MonoArg::Type(dyn_ty)],
                    ty.span,
                )?;
                self.tait_types.insert(box_ty);
                Ok(box_ty)
            }
            TypeExprKind::ImplTrait(__it)
                if let ImplTraitTypeExpr {
                    bounds,
                    bound_args,
                    assoc_bounds,
                    ..
                } = __it.as_ref()
                    && self.allow_tait =>
            {
                let is_marker = |p: &[String]| {
                    matches!(
                        p.last().map(String::as_str),
                        Some(
                            "Send"
                                | "Sync"
                                | "Unpin"
                                | "Sized"
                                | "MetaSized"
                                | "PointeeSized"
                                | "Copy"
                                | "Clone"
                                | "DynSend"
                                | "DynSync"
                        )
                    )
                };
                let primary_path = bounds
                    .iter()
                    .find(|p| !is_marker(p))
                    .or_else(|| bounds.first())
                    .cloned()
                    .unwrap_or_else(|| alloc::vec![String::from("Any")]);
                let trait_id = self
                    .resolve_trait_path(&primary_path, mod_id)
                    .map(|tid| tid.0 as usize)
                    .unwrap_or(usize::MAX - 1);
                let mut type_args = Vec::new();
                if let Some((_, gargs)) = bound_args.iter().find(|(bp, _)| bp == &primary_path) {
                    for ga in gargs {
                        if let GenericArg::Type(te) = ga {
                            type_args.push(self.resolve_type(te, mod_id, self_ty)?);
                        }
                    }
                }
                let mut resolved_assocs = Vec::new();
                for (_, aname, ate) in assoc_bounds {
                    let aty = self.resolve_type(ate, mod_id, self_ty)?;
                    resolved_assocs.push((aname.clone(), aty));
                }
                let dyn_ty = self.types.intern_dyn_trait(DynTraitType {
                    trait_id,
                    name: primary_path.join("::"),
                    type_args,
                    assoc_bindings: resolved_assocs,
                    fn_sig: None,
                });
                let box_gid = self.core_box_gid().ok_or_else(|| {
                    RustError::new(Phase::Sema, ty.span, "core::boxed::Box not found for TAIT")
                })?;
                let box_ty = self.instantiate_generic_type_mono(
                    box_gid,
                    alloc::vec![MonoArg::Type(dyn_ty)],
                    ty.span,
                )?;
                self.tait_types.insert(box_ty);
                Ok(box_ty)
            }
            TypeExprKind::ImplFn(_) | TypeExprKind::ImplTrait(_) => Err(RustError::new(
                Phase::Sema,
                ty.span,
                "`impl Trait` is only allowed in function parameter or return type positions",
            )),
            TypeExprKind::DynTrait(__dt) => {
                let DynTraitTypeExpr {
                    path,
                    args,
                    assoc_bindings,
                    fn_bound,
                } = __dt.as_ref();
                if let Some(fb) = fn_bound {
                    let mut ptys = Vec::with_capacity(fb.params.len());
                    for p in &fb.params {
                        ptys.push(self.resolve_type(p, mod_id, self_ty)?);
                    }
                    let rty = match &fb.ret {
                        Some(r) => self.resolve_type(r, mod_id, self_ty)?,
                        None => TY_UNIT,
                    };
                    return Ok(self.types.intern_dyn_trait(DynTraitType {
                        trait_id: usize::MAX,
                        name: path.join("::"),
                        type_args: Vec::new(),
                        assoc_bindings: Vec::new(),
                        fn_sig: Some((ptys, rty)),
                    }));
                }
                let trait_id = self
                    .resolve_trait_path(path, mod_id)
                    .map(|tid| tid.0 as usize)
                    .unwrap_or(usize::MAX - 1);
                let mut type_args = Vec::new();
                for ga in args {
                    if let GenericArg::Type(te) = ga {
                        type_args.push(self.resolve_type(te, mod_id, self_ty)?);
                    }
                }
                if trait_id < self.traits.len() {
                    let tr_mod = self.traits[trait_id].mod_id;
                    let tr_gens = self.traits[trait_id].decl.generics.clone();
                    let mut subst = SubstEnv::default();
                    let mut ti = 0usize;
                    for gp in &tr_gens {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam { name, default, .. } = __tp.as_ref()
                        {
                            if let Some(&tid) = type_args.get(ti) {
                                subst.types.insert(name.clone(), tid);
                                ti += 1;
                            } else if let Some(def_te) = default {
                                self.push_subst(subst.clone());
                                let def_res = self.resolve_type(def_te, tr_mod, None);
                                self.pop_subst();
                                if let Ok(def_ty) = def_res {
                                    type_args.push(def_ty);
                                    subst.types.insert(name.clone(), def_ty);
                                    ti += 1;
                                }
                            }
                        }
                    }
                }
                let mut resolved_assocs = Vec::with_capacity(assoc_bindings.len());
                for (aname, ate) in assoc_bindings {
                    let aty = self.resolve_type(ate, mod_id, self_ty)?;
                    resolved_assocs.push((aname.clone(), aty));
                }
                if trait_id < self.traits.len()
                    && !self.traits[trait_id].decl.supertrait_assocs.is_empty()
                {
                    let tr_mod = self.traits[trait_id].mod_id;
                    let tr_gens = self.traits[trait_id].decl.generics.clone();
                    let tr_assocs = self.traits[trait_id].decl.supertrait_assocs.clone();
                    let mut subst = SubstEnv::default();
                    let mut ti = 0usize;
                    for gp in &tr_gens {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam { name, .. } = __tp.as_ref()
                            && let Some(&tid) = type_args.get(ti)
                        {
                            subst.types.insert(name.clone(), tid);
                            ti += 1;
                        }
                    }
                    self.push_subst(subst);
                    for (_, aname, ate) in &tr_assocs {
                        if !resolved_assocs.iter().any(|(n, _)| n == aname)
                            && let Ok(aty) = self.resolve_type(ate, tr_mod, None)
                        {
                            resolved_assocs.push((aname.clone(), aty));
                        }
                    }
                    self.pop_subst();
                }
                let canonical_name = if trait_id < self.traits.len() {
                    self.traits[trait_id].decl.name.clone()
                } else {
                    path.join("::")
                };
                Ok(self.types.intern_dyn_trait(DynTraitType {
                    trait_id,
                    name: canonical_name,
                    type_args,
                    assoc_bindings: resolved_assocs,
                    fn_sig: None,
                }))
            }
            TypeExprKind::Qualified(__qt) => {
                let QualifiedTypeExpr {
                    self_ty: qself,
                    trait_path,
                    trait_args,
                    assoc,
                    args,
                    ..
                } = __qt.as_ref();
                let concrete = self.resolve_type(qself, mod_id, self_ty)?;
                let req_trait = trait_path
                    .as_ref()
                    .and_then(|tp| self.resolve_trait_path(tp, mod_id));
                let tr_gens =
                    req_trait.map(|btid| self.traits[btid.0 as usize].decl.generics.clone());
                let mut trait_arg_tys = Vec::new();
                let mut trait_const_args: Vec<(usize, i128)> = Vec::new();
                for (gidx, ga) in trait_args.iter().enumerate() {
                    if let Some(GenericParam::Const(__cp)) =
                        tr_gens.as_ref().and_then(|gs| gs.get(gidx))
                        && let ConstGenericParam { ty: cty_te, .. } = __cp.as_ref()
                    {
                        let tr_mod =
                            req_trait.map_or(mod_id, |btid| self.traits[btid.0 as usize].mod_id);
                        if let Ok(cty) = self.resolve_type(cty_te, tr_mod, None)
                            && let Ok(cv) =
                                self.eval_generic_const_arg(ga, cty, mod_id, self_ty, ty.span)
                        {
                            trait_const_args.push((gidx, cv));
                        }
                        continue;
                    }
                    if let GenericArg::Type(te) = ga {
                        trait_arg_tys.push(self.resolve_type(te, mod_id, self_ty)?);
                    }
                }
                let mut resolved = None;
                if !trait_const_args.is_empty()
                    && args.is_empty()
                    && let Some(btid) = req_trait
                {
                    self.sync_trait_impl_index();
                    let tr_mod = self.traits[btid.0 as usize].mod_id;
                    let cands = self.collect_trait_impl_candidates(btid, concrete);
                    for imp_idx in cands {
                        let imp_mod = self.trait_impls[imp_idx].mod_id;
                        let block = alloc::rc::Rc::clone(&self.trait_impls[imp_idx].block);
                        let Some((_, ref imp_targs)) = block.trait_path else {
                            continue;
                        };
                        let Some(subst) = self.match_impl_target_with_trait_args(
                            &block.generics,
                            &block.target,
                            concrete,
                            Some(btid),
                            imp_targs,
                            &trait_arg_tys,
                            imp_mod,
                        ) else {
                            continue;
                        };
                        self.push_subst(subst.clone());
                        let consts_ok = trait_const_args.iter().all(|&(gidx, want_v)| {
                            let Some(imp_ga) = imp_targs.get(gidx) else {
                                return false;
                            };
                            let Some(GenericParam::Const(__cp)) =
                                tr_gens.as_ref().and_then(|gs| gs.get(gidx))
                            else {
                                return false;
                            };
                            let ConstGenericParam { ty: cty_te, .. } = __cp.as_ref();
                            let Ok(cty) = self.resolve_type(cty_te, tr_mod, None) else {
                                return false;
                            };
                            self.eval_generic_const_arg(
                                imp_ga,
                                cty,
                                imp_mod,
                                Some(concrete),
                                ty.span,
                            )
                            .ok()
                                == Some(want_v)
                        });
                        if consts_ok
                            && let Some((ate, _, eval_mod)) = self
                                .lookup_trait_impl_or_default_type(
                                    &self.trait_impls[imp_idx],
                                    assoc,
                                )
                            && let Ok(res_ty) = self.resolve_type(&ate, eval_mod, Some(concrete))
                        {
                            self.pop_subst();
                            resolved = Some(res_ty);
                            break;
                        }
                        self.pop_subst();
                    }
                }
                if resolved.is_none() {
                    resolved = if args.is_empty() && trait_arg_tys.is_empty() {
                        self.resolve_assoc_type(concrete, req_trait, assoc)
                    } else {
                        self.resolve_assoc_type_with_args(
                            concrete,
                            req_trait,
                            &trait_arg_tys,
                            assoc,
                            args,
                            mod_id,
                            self_ty,
                            ty.span,
                        )
                    };
                }
                if let Some(tid) = resolved {
                    return Ok(tid);
                }
                Err(RustError::new(
                    Phase::Sema,
                    ty.span,
                    format!(
                        "cannot resolve associated type `{}::{assoc}`",
                        self.types.type_name(concrete)
                    ),
                ))
            }
            TypeExprKind::Path { segs, args } => {
                if !args.is_empty() {
                    if let Some(gid) = self.resolve_generic_type_path(segs, mod_id) {
                        return self.instantiate_generic_type(gid, args, mod_id, self_ty, ty.span);
                    }
                    if segs.len() >= 2
                        && let Some(base_ty) = self.resolve_type_path_or_assoc(
                            &segs[..segs.len() - 1],
                            mod_id,
                            self_ty,
                        )
                        && let Some(tid) = self.resolve_assoc_type_with_args(
                            base_ty,
                            None,
                            &[],
                            segs.last().unwrap(),
                            args,
                            mod_id,
                            self_ty,
                            ty.span,
                        )
                    {
                        return Ok(tid);
                    }
                    let is_pending_local_alias = !self.pending_alias_names.is_empty()
                        && if segs.len() == 1 {
                            self.pending_alias_names
                                .contains(&(mod_id, segs[0].clone()))
                        } else {
                            self.resolve_module_path(&segs[..segs.len() - 1], mod_id)
                                .is_some_and(|m| {
                                    self.pending_alias_names
                                        .contains(&(m, segs.last().unwrap().clone()))
                                })
                        };
                    if !is_pending_local_alias && self.resolve_trait_path(segs, mod_id).is_some() {
                        return self.resolve_type(
                            &TypeExpr {
                                kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                                    path: segs.clone(),
                                    args: args.to_vec(),
                                    assoc_bindings: Vec::new(),
                                    fn_bound: None,
                                })),
                                span: ty.span,
                            },
                            mod_id,
                            self_ty,
                        );
                    }
                    return Err(RustError::new(
                        Phase::Sema,
                        ty.span,
                        format!("unknown generic type `{}`", segs.join("::")),
                    ));
                }
                if let Some(tid) = self.resolve_type_path(segs, mod_id, self_ty) {
                    return Ok(tid);
                }
                if segs.len() >= 2
                    && let Some(tid) = self.resolve_type_path_or_assoc(segs, mod_id, self_ty)
                {
                    return Ok(tid);
                }
                if let Some(gid) = self.resolve_generic_type_path(segs, mod_id) {
                    return self.instantiate_generic_type(gid, &[], mod_id, self_ty, ty.span);
                }
                let is_pending_local_alias = !self.pending_alias_names.is_empty()
                    && if segs.len() == 1 {
                        self.pending_alias_names
                            .contains(&(mod_id, segs[0].clone()))
                    } else {
                        self.resolve_module_path(&segs[..segs.len() - 1], mod_id)
                            .is_some_and(|m| {
                                self.pending_alias_names
                                    .contains(&(m, segs.last().unwrap().clone()))
                            })
                    };
                if !is_pending_local_alias && self.resolve_trait_path(segs, mod_id).is_some() {
                    return self.resolve_type(
                        &TypeExpr {
                            kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                                path: segs.clone(),
                                args: Vec::new(),
                                assoc_bindings: Vec::new(),
                                fn_bound: None,
                            })),
                            span: ty.span,
                        },
                        mod_id,
                        self_ty,
                    );
                }
                let msg = if segs.len() >= 2
                    && segs[0] == "Self"
                    && let Some(st) = self_ty
                {
                    format!(
                        "unknown associated type `{}::{}`",
                        self.types.type_name(st),
                        segs[1..].join("::")
                    )
                } else {
                    format!("unknown type `{}`", segs.join("::"))
                };
                Err(RustError::new(Phase::Sema, ty.span, msg))
            }
        }
    }

    /// Resolve a type path that may include associated type projections such as
    /// `Self::Bits`, `T::Item`, or `Self::Bits::Inner`.
    pub(crate) fn resolve_type_path_or_assoc(
        &mut self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        if let Some(tid) = self.resolve_type_path(segs, mod_id, self_ty) {
            return Some(tid);
        }
        if segs.len() < 2 {
            return None;
        }
        for split in (1..segs.len()).rev() {
            if let Some(mut cur_ty) = self.resolve_type_path(&segs[..split], mod_id, self_ty) {
                let mut ok = true;
                for (step_idx, assoc) in segs[split..].iter().enumerate() {
                    let mut next_ty = None;
                    if step_idx == 0 && split == 1 {
                        let bound_hints = self
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned();
                        if let Some(hints) = bound_hints {
                            for (btid, btargs) in &hints {
                                if let Some(t) = self.resolve_assoc_type_with_args(
                                    cur_ty,
                                    Some(*btid),
                                    btargs,
                                    assoc,
                                    &[],
                                    mod_id,
                                    self_ty,
                                    Span::DUMMY,
                                ) {
                                    next_ty = Some(t);
                                    break;
                                }
                            }
                            if next_ty.is_none() {
                                for (btid, _) in &hints {
                                    let supers = self.collect_supertraits(*btid);
                                    for stid in supers {
                                        if stid == *btid {
                                            continue;
                                        }
                                        if let Some(t) = self.resolve_assoc_type_with_args(
                                            cur_ty,
                                            Some(stid),
                                            &[],
                                            assoc,
                                            &[],
                                            mod_id,
                                            self_ty,
                                            Span::DUMMY,
                                        ) {
                                            next_ty = Some(t);
                                            break;
                                        }
                                    }
                                    if next_ty.is_some() {
                                        break;
                                    }
                                }
                            }
                            if next_ty.is_none() {
                                for (_, btargs) in &hints {
                                    if let Some(t) = self.resolve_assoc_type_with_args(
                                        cur_ty,
                                        None,
                                        btargs,
                                        assoc,
                                        &[],
                                        mod_id,
                                        self_ty,
                                        Span::DUMMY,
                                    ) {
                                        next_ty = Some(t);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if next_ty.is_none() {
                        next_ty = self.resolve_assoc_type(cur_ty, None, assoc);
                    }
                    if let Some(t) = next_ty {
                        cur_ty = t;
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return Some(cur_ty);
                }
            }
        }
        None
    }

    pub(crate) fn resolve_extern_crate(&self, mod_id: usize, name: &str) -> Option<usize> {
        let root = self.modules[mod_id].crate_root;
        if let Some(deps) = self.crate_root_deps.get(&root)
            && let Some(&target) = deps.get(name)
        {
            return Some(target);
        }
        self.extern_crates.get(name).copied()
    }

    pub(crate) fn resolve_module_path(&self, segs: &[String], from_mod: usize) -> Option<usize> {
        let mut cur = from_mod;
        let mut idx = 0;
        let leading_abs = segs.first().is_some_and(String::is_empty);
        if leading_abs || segs.first().is_some_and(|s| s == "crate") {
            cur = self.modules[from_mod].crate_root;
            idx = 1;
        }
        while idx < segs.len() {
            let s = &segs[idx];
            if s == "self" {
                while self.modules[cur].is_transparent_scope {
                    let Some(p) = self.modules[cur].parent else {
                        break;
                    };
                    cur = p;
                }
                idx += 1;
                continue;
            }
            if s == "super" {
                while self.modules[cur].is_transparent_scope {
                    cur = self.modules[cur].parent?;
                }
                cur = self.modules[cur].parent?;
                idx += 1;
                continue;
            }
            // For leading `::crate_name::...`, check `core`/`std`/`alloc` and `--extern` crates first.
            if leading_abs && idx == 1 {
                if (s == "core"
                    || (s == "std"
                        && (!self.has_extern_std
                            || self.resolve_extern_crate(from_mod, "std").is_none()))
                    || (s == "alloc"
                        && (!self.has_extern_alloc
                            || self.resolve_extern_crate(from_mod, "alloc").is_none())))
                    && let Some(cm) = self.core_mod_id
                {
                    cur = cm;
                    idx += 1;
                    continue;
                }
                if let Some(em) = self.resolve_extern_crate(from_mod, s) {
                    cur = em;
                    idx += 1;
                    continue;
                }
            }
            if let Some(&sub) = self.modules[cur].submodules.get(s) {
                if idx == 0
                    && !leading_abs
                    && segs.len() > 1
                    && let Some(em) = self.resolve_extern_crate(from_mod, s)
                    && em != sub
                {
                    if let Some(m) = self.resolve_module_path(&segs[1..], sub) {
                        return Some(m);
                    }
                    cur = em;
                    idx += 1;
                    continue;
                }
                cur = sub;
                idx += 1;
                continue;
            }
            // Anonymous `const _: () = { ... }` scopes share their enclosing module's
            // submodules, which take precedence over extern crates of the same name.
            if idx == 0 && !leading_abs && self.modules[cur].is_transparent_scope {
                let mut twalk = cur;
                let mut tfound = None;
                while self.modules[twalk].is_transparent_scope {
                    let Some(p) = self.modules[twalk].parent else {
                        break;
                    };
                    if let Some(&sub) = self.modules[p].submodules.get(s) {
                        tfound = Some(sub);
                        break;
                    }
                    twalk = p;
                }
                if let Some(sub) = tfound {
                    if segs.len() > 1
                        && let Some(em) = self.resolve_extern_crate(from_mod, s)
                        && em != sub
                    {
                        if let Some(m) = self.resolve_module_path(&segs[1..], sub) {
                            return Some(m);
                        }
                        cur = em;
                        idx += 1;
                        continue;
                    }
                    cur = sub;
                    idx += 1;
                    continue;
                }
            }
            // Allow resolving a sibling/root module, `core`/`std`/`alloc`, or `--extern` crate at the first segment.
            if idx == 0 {
                if (s == "core"
                    || (s == "std"
                        && (!self.has_extern_std
                            || self.resolve_extern_crate(from_mod, "std").is_none()))
                    || (s == "alloc"
                        && (!self.has_extern_alloc
                            || self.resolve_extern_crate(from_mod, "alloc").is_none())))
                    && let Some(cm) = self.core_mod_id
                {
                    cur = cm;
                    idx += 1;
                    continue;
                }
                if let Some(em) = self.resolve_extern_crate(from_mod, s) {
                    cur = em;
                    idx += 1;
                    continue;
                }
                let mut walk = self.modules[cur].parent;
                let mut found = None;
                while let Some(p) = walk {
                    if let Some(&sub) = self.modules[p].submodules.get(s) {
                        found = Some(sub);
                        break;
                    }
                    walk = self.modules[p].parent;
                }
                if let Some(sub) = found {
                    cur = sub;
                    idx += 1;
                    continue;
                }
            }
            return None;
        }
        Some(cur)
    }

    pub(crate) fn compute_offset_of(
        &mut self,
        ty_expr: &TypeExpr,
        fields: &[FieldName],
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
    ) -> Result<u64, RustError> {
        let ty = self.resolve_type(ty_expr, mod_id, self_ty)?;
        self.offset_of(ty, fields, span)
    }

    /// The offset of the field that `fields` name one after the other in `ty`.
    pub(crate) fn offset_of(
        &self,
        ty: TypeId,
        fields: &[FieldName],
        span: Span,
    ) -> Result<u64, RustError> {
        let mut cur_ty = ty;
        let mut total_off = 0u64;
        for f in fields {
            match self.types.get(cur_ty).clone() {
                TypeKind::Struct(st) => {
                    let fname = match f {
                        FieldName::Named(n) => n.clone(),
                        FieldName::Index(i) => format!("{i}"),
                    };
                    let fi = st
                        .fields
                        .iter()
                        .find(|sf| sf.name == fname)
                        .ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                span,
                                format!("no field `{fname}` on type `{}`", st.name),
                            )
                        })?;
                    total_off = total_off.saturating_add(fi.offset);
                    cur_ty = fi.ty;
                }
                TypeKind::Union(ut) => {
                    let fname = match f {
                        FieldName::Named(n) => n.clone(),
                        FieldName::Index(i) => format!("{i}"),
                    };
                    let fi = ut
                        .fields
                        .iter()
                        .find(|uf| uf.name == fname)
                        .ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                span,
                                format!("no field `{fname}` on union `{}`", ut.name),
                            )
                        })?;
                    cur_ty = fi.ty;
                }
                TypeKind::Tuple(tt) => {
                    let FieldName::Index(idx) = f else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "tuple offset_of field must be an integer index",
                        ));
                    };
                    let i = *idx as usize;
                    if i >= tt.elems.len() {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "tuple index out of bounds in offset_of!",
                        ));
                    }
                    total_off = total_off.saturating_add(tt.offsets[i]);
                    cur_ty = tt.elems[i];
                }
                _ => {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "cannot take field offset of type `{}`",
                            self.types.type_name(cur_ty)
                        ),
                    ));
                }
            }
        }
        Ok(total_off)
    }

    pub(crate) fn resolve_type_path(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = segs[0].as_str();
            if name == "Self" {
                return self_ty;
            }
            if let Some(tid) = self.lookup_subst_type(name) {
                return Some(tid);
            }
            if let Some(&tid) = self.modules[mod_id].types.get(name) {
                return Some(tid);
            }
            if self.modules[mod_id].generic_types.contains_key(name)
                || self.modules[mod_id].traits.contains_key(name)
            {
                return None;
            }
            let mut anon_cur = mod_id;
            while self.modules[anon_cur].is_transparent_scope {
                let Some(parent) = self.modules[anon_cur].parent else {
                    break;
                };
                if let Some(&tid) = self.modules[parent].types.get(name) {
                    return Some(tid);
                }
                if self.modules[parent].generic_types.contains_key(name)
                    || self.modules[parent].traits.contains_key(name)
                {
                    return None;
                }
                anon_cur = parent;
            }
            if let Some(prim) = primitive_type(name) {
                return Some(prim);
            }
            if !self.pending_use_names.is_empty()
                && self.pending_use_names.contains(&(mod_id, name.to_string()))
            {
                return None;
            }
            if let Some(pm) = self.prelude_mod_id
                && let Some(&tid) = self.modules[pm].types.get(name)
            {
                return Some(tid);
            }
            // Walk ancestor modules if not found in current module or prelude.
            let mut cur = self.modules[mod_id].parent;
            while let Some(m) = cur {
                if let Some(&tid) = self.modules[m].types.get(name) {
                    return Some(tid);
                }
                if self.modules[m].generic_types.contains_key(name)
                    || self.modules[m].traits.contains_key(name)
                {
                    return None;
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        let last = segs.last()?;
        self.modules[target_mod].types.get(last).copied()
    }

    pub(crate) fn is_in_core_module(&self, mut mod_id: usize) -> bool {
        let Some(cm) = self.core_mod_id else {
            return false;
        };
        loop {
            if mod_id == cm {
                return true;
            }
            let Some(p) = self.modules[mod_id].parent else {
                return false;
            };
            mod_id = p;
        }
    }

    pub(crate) fn box_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        let (gid, args) = self.mono_type_origin.get(&ty)?;
        let tpl = &self.generic_types[gid.0 as usize];
        if tpl.name == "Box"
            && self.is_in_core_module(tpl.mod_id)
            && let Some(MonoArg::Type(inner)) = args.first()
        {
            return Some(*inner);
        }
        None
    }

    pub(crate) fn peel_matching_transparent_wrappers(
        &self,
        mut a: TypeId,
        mut b: TypeId,
    ) -> (TypeId, TypeId) {
        for _ in 0..8 {
            if a == b {
                break;
            }
            if let (Some((ga, _)), Some((gb, _))) =
                (self.mono_type_origin.get(&a), self.mono_type_origin.get(&b))
                && ga == gb
                && let (TypeKind::Struct(sa), TypeKind::Struct(sb)) =
                    (self.types.get(a), self.types.get(b))
                && !sa.fields.is_empty()
                && sa.fields.len() == sb.fields.len()
                && sa.fields[..sa.fields.len() - 1]
                    .iter()
                    .zip(sb.fields[..sb.fields.len() - 1].iter())
                    .all(|(fa, fb)| fa.ty == fb.ty && fa.offset == fb.offset)
            {
                let last = sa.fields.len() - 1;
                a = sa.fields[last].ty;
                b = sb.fields[last].ty;
            } else {
                break;
            }
        }
        (a, b)
    }

    pub(crate) fn vec_elem_ty(&self, ty: TypeId) -> Option<TypeId> {
        let (gid, args) = self.mono_type_origin.get(&ty)?;
        let tpl = &self.generic_types[gid.0 as usize];
        if tpl.name == "Vec"
            && self.is_in_core_module(tpl.mod_id)
            && let Some(MonoArg::Type(elem)) = args.first()
        {
            return Some(*elem);
        }
        None
    }

    pub(crate) fn rc_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        let (gid, args) = self.mono_type_origin.get(&ty)?;
        let tpl = &self.generic_types[gid.0 as usize];
        if (tpl.name == "Rc" || tpl.name == "Arc")
            && self.is_in_core_module(tpl.mod_id)
            && let Some(MonoArg::Type(inner)) = args.first()
        {
            return Some(*inner);
        }
        None
    }

    /// The field of an `AssertUnwindSafe`, which is callable when the field is.
    pub(crate) fn unwind_safe_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        let (gid, args) = self.mono_type_origin.get(&ty)?;
        let tpl = &self.generic_types[gid.0 as usize];
        match args.first() {
            Some(MonoArg::Type(inner))
                if tpl.name == "AssertUnwindSafe" && self.is_in_core_module(tpl.mod_id) =>
            {
                Some(*inner)
            }
            _ => None,
        }
    }

    /// Whether the pointee of this standard library pointer can unsize, as `CoerceUnsized`
    /// defines; that of `Pin` unsizes inside the pinned pointer.
    pub(crate) fn is_unsizing_pointer(&self, gid: GenericTypeId) -> bool {
        let tpl = &self.generic_types[gid.0 as usize];
        matches!(
            tpl.name.as_str(),
            "Box" | "Rc" | "Arc" | "Weak" | "Pin" | "NonNull"
        ) && self.is_in_core_module(tpl.mod_id)
    }

    pub(crate) fn weak_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        let (gid, args) = self.mono_type_origin.get(&ty)?;
        let tpl = &self.generic_types[gid.0 as usize];
        if tpl.name == "Weak"
            && self.is_in_core_module(tpl.mod_id)
            && let Some(MonoArg::Type(inner)) = args.first()
        {
            return Some(*inner);
        }
        None
    }

    #[inline]
    pub(crate) fn core_string_ty(&self) -> Option<TypeId> {
        self.core_ids.string_ty
    }

    pub(crate) fn core_f16_ty(&self) -> Option<TypeId> {
        self.modules[self.core_mod_id?].types.get("f16").copied()
    }

    /// The type of a C string literal, `&CStr`.
    pub(crate) fn c_str_ref_ty(&mut self, span: Span) -> Result<TypeId, RustError> {
        let c_str = self
            .core_mod_id
            .and_then(|cm| self.modules[cm].submodules.get("ffi").copied())
            .and_then(|fm| self.modules[fm].types.get("CStr").copied())
            .ok_or_else(|| {
                RustError::new(
                    Phase::Sema,
                    span,
                    "a C string literal needs `core::ffi::CStr`",
                )
            })?;
        Ok(self.types.intern_ref(false, c_str))
    }

    #[inline]
    pub(crate) fn is_string_ty(&self, ty: TypeId) -> bool {
        self.core_ids.string_ty == Some(ty)
    }

    #[inline]
    pub(crate) fn core_vec_gid(&self) -> Option<GenericTypeId> {
        self.core_ids.vec_gid
    }

    #[inline]
    pub(crate) fn core_option_gid(&self) -> Option<GenericTypeId> {
        self.core_ids.option_gid
    }

    #[inline]
    pub(crate) fn core_result_gid(&self) -> Option<GenericTypeId> {
        self.core_ids.result_gid
    }

    #[inline]
    pub(crate) fn core_trait_id(&self, submod: &str, name: &str) -> Option<TraitId> {
        match (submod, name) {
            ("ops", "Deref") => self.core_ids.deref,
            ("ops", "DerefMut") => self.core_ids.deref_mut,
            ("iter", "Iterator") => self.core_ids.iterator,
            ("iter", "IntoIterator") => self.core_ids.into_iterator,
            ("iter", "FromIterator") => self.core_ids.from_iterator,
            ("iter", "Extend") => self.core_ids.extend,
            ("convert", "From") => self.core_ids.from,
            ("convert", "Into") => self.core_ids.into,
            ("convert", "TryFrom") => self.core_ids.try_from,
            ("convert", "TryInto") => self.core_ids.try_into,
            ("convert", "AsRef") => self.core_ids.as_ref,
            ("convert", "AsMut") => self.core_ids.as_mut,
            ("clone", "Clone") => self.core_ids.clone,
            ("cmp", "PartialEq") => self.core_ids.partial_eq,
            ("default", "Default") => self.core_ids.default,
            ("fmt", "Debug") => self.core_ids.debug,
            ("fmt", "Pointer") => self.core_ids.pointer,
            ("future", "Future") => self.core_ids.future,
            ("future", "IntoFuture") => self.core_ids.into_future,
            ("io", "Write") => self.core_ids.io_write,
            ("borrow", "Borrow") => self.core_ids.borrow,
            ("borrow", "BorrowMut") => self.core_ids.borrow_mut,
            ("ops", "Fn") => self.core_ids.fn_trait,
            ("ops", "FnMut") => self.core_ids.fn_mut,
            ("ops", "FnOnce") => self.core_ids.fn_once,
            ("ops", "Index") => self.core_ids.index,
            ("ops", "IndexMut") => self.core_ids.index_mut,
            ("str", "FromStr") => self.core_ids.from_str,
            _ => {
                let cm = self.core_mod_id?;
                let &sm = self.modules[cm].submodules.get(submod)?;
                self.modules[sm].traits.get(name).copied()
            }
        }
    }

    pub(crate) fn resolve_enum_variant_path(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<(TypeId, usize)> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&ev) = self.modules[m].enum_variants.get(name) {
                    return Some(ev);
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let vname = segs.last()?;
        if let Some(target_mod) = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)
            && let Some(&ev) = self.modules[target_mod].enum_variants.get(vname)
        {
            return Some(ev);
        }
        let enum_ty = self.resolve_type_path(&segs[..segs.len() - 1], mod_id, self_ty)?;
        if let TypeKind::Enum(e) = self.types.get(enum_ty)
            && let Some(idx) = e.variants.iter().position(|v| v.name == *vname)
        {
            return Some((enum_ty, idx));
        }
        None
    }

    /// As [`Self::resolve_enum_variant_path`], with the enum also named through an
    /// associated type (`Self::Assoc::Variant`).
    pub(crate) fn resolve_enum_variant_path_or_assoc(
        &mut self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<(TypeId, usize)> {
        if let Some(found) = self.resolve_enum_variant_path(segs, mod_id, self_ty) {
            return Some(found);
        }
        let (vname, owner) = segs.split_last()?;
        if owner.is_empty() {
            return None;
        }
        let enum_ty = self.resolve_type_path_or_assoc(owner, mod_id, self_ty)?;
        let TypeKind::Enum(e) = self.types.get(enum_ty) else {
            return None;
        };
        let idx = e.variants.iter().position(|v| v.name == *vname)?;
        Some((enum_ty, idx))
    }

    /// Zero-clone lookup for module/inherent `const` items stored in `Sema`.
    pub(crate) fn resolve_const_path_ref(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<(&ConstVal, TypeId)> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            if self.lookup_subst_const(name).is_some() {
                return None;
            }
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some((v, t)) = self.modules[m].consts.get(name) {
                    return Some((v, *t));
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let last = segs.last()?;
        if let Some(ty) = self.resolve_type_path(&segs[..segs.len() - 1], mod_id, self_ty) {
            if let Some((v, t)) = self.get_inherent_const(ty, last) {
                return Some((v, *t));
            }
            return None;
        }
        if segs.len() == 2
            && segs[0] == "char"
            && let Some(cm) = self.core_mod_id
            && let Some(&cmod) = self.modules[cm].submodules.get("char")
            && let Some((v, t)) = self.modules[cmod].consts.get(last)
        {
            return Some((v, *t));
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        self.modules[target_mod]
            .consts
            .get(last)
            .map(|(v, t)| (v, *t))
    }

    pub(crate) fn resolve_const_path(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<(ConstVal, TypeId)> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            if let Some((val, ty)) = self.lookup_subst_const(name) {
                return Some((ConstVal::Int(val), ty));
            }
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(cv) = self.modules[m].consts.get(name) {
                    return Some(cv.clone());
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        // Associated const: `Type::CONST` or `Self::CONST` or `i32::MAX`.
        let last = segs.last()?;
        if let Some(ty) = self.resolve_type_path(&segs[..segs.len() - 1], mod_id, self_ty) {
            if let Some(cv) = self.get_inherent_const(ty, last) {
                return Some(cv.clone());
            }
            if let Some(cv) = builtin_type_const(&self.types, ty, last) {
                return Some(cv);
            }
        } else if let Some(gid) = self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
            && let Some(cv) = self.lookup_unique_gid_inherent_const(gid, last)
        {
            return Some(cv);
        }
        if segs.len() == 2
            && segs[0] == "char"
            && let Some(cm) = self.core_mod_id
            && let Some(&cmod) = self.modules[cm].submodules.get("char")
            && let Some(cv) = self.modules[cmod].consts.get(last)
        {
            return Some(cv.clone());
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        self.modules[target_mod].consts.get(last).cloned()
    }

    pub(crate) fn resolve_static_path(
        &self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<(GlobalId, TypeId)> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&(gid, _)) = self.modules[m].statics.get(name) {
                    return Some((gid, self.globals[gid.0 as usize].ty));
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        let last = segs.last()?;
        self.modules[target_mod]
            .statics
            .get(last)
            .map(|&(gid, _)| (gid, self.globals[gid.0 as usize].ty))
    }

    pub(crate) fn resolve_fn_path(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<FnId> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&fid) = self.modules[m].fns.get(name) {
                    return Some(fid);
                }
                if self.modules[m].generic_fns.contains_key(name)
                    || self.modules[m].extern_fns.contains_key(name)
                {
                    return None;
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let last = segs.last()?;
        // Associated function `Type::new` or `Self::new` (skip when `segs[0]` is a generic
        // type parameter `T`, where `T::method` must resolve through trait bounds, not inherent methods).
        if !(segs.len() == 2 && self.lookup_subst_type(&segs[0]).is_some())
            && let Some(ty) = self.resolve_type_path(&segs[..segs.len() - 1], mod_id, self_ty)
            && let Some(fid) = self.get_inherent_method(ty, last)
        {
            return Some(fid);
        }
        // Primitive `char::from_u32` / `char::from_digit` -> `core::char::*`.
        if segs.len() == 2
            && segs[0] == "char"
            && let Some(cm) = self.core_mod_id
            && let Some(&cmod) = self.modules[cm].submodules.get("char")
            && let Some(&fid) = self.modules[cmod].fns.get(last)
        {
            return Some(fid);
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        self.modules[target_mod].fns.get(last).copied()
    }

    pub(crate) fn resolve_extern_fn_path(
        &self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<ExternFnId> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&eid) = self.modules[m].extern_fns.get(name) {
                    return Some(eid);
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        let last = segs.last()?;
        self.modules[target_mod].extern_fns.get(last).copied()
    }
}

pub(in crate::rust::sema) fn primitive_type(name: &str) -> Option<TypeId> {
    Some(match name {
        "bool" => TY_BOOL,
        "char" => TY_CHAR,
        "i8" => TY_I8,
        "i16" => TY_I16,
        "i32" => TY_I32,
        "i64" => TY_I64,
        "i128" => TY_I128,
        "isize" => TY_ISIZE,
        "u8" => TY_U8,
        "u16" => TY_U16,
        "u32" => TY_U32,
        "u64" => TY_U64,
        "u128" => TY_U128,
        "usize" => TY_USIZE,
        "f32" => TY_F32,
        "f64" => TY_F64,
        "str" => TY_STR,
        _ => return None,
    })
}

pub(super) fn builtin_type_const(
    types: &TypeTable,
    ty: TypeId,
    name: &str,
) -> Option<(ConstVal, TypeId)> {
    match types.get(ty) {
        TypeKind::Char => match name {
            "MIN" => Some((ConstVal::Char(0), TY_CHAR)),
            "MAX" => Some((ConstVal::Char(0x10_FFFF), TY_CHAR)),
            "REPLACEMENT_CHARACTER" => Some((ConstVal::Char(0xFFFD), TY_CHAR)),
            "MAX_LEN_UTF8" => Some((ConstVal::Int(4), TY_USIZE)),
            "MAX_LEN_UTF16" => Some((ConstVal::Int(2), TY_USIZE)),
            _ => None,
        },
        TypeKind::Int(k) => match name {
            "MIN" => Some((ConstVal::Int(k.min_val()), ty)),
            "MAX" => Some((ConstVal::Int(k.max_val_u128() as i128), ty)),
            "BITS" => Some((ConstVal::Int(i128::from(k.bits())), TY_U32)),
            _ => None,
        },
        TypeKind::Float(FloatKind::F32) => match name {
            "MIN" => Some((ConstVal::Float(f64::from(f32::MIN)), ty)),
            "MAX" => Some((ConstVal::Float(f64::from(f32::MAX)), ty)),
            "INFINITY" => Some((ConstVal::Float(f64::from(f32::INFINITY)), ty)),
            "NEG_INFINITY" => Some((ConstVal::Float(f64::from(f32::NEG_INFINITY)), ty)),
            "NAN" => Some((ConstVal::Float(f64::from(f32::NAN)), ty)),
            "EPSILON" => Some((ConstVal::Float(f64::from(f32::EPSILON)), ty)),
            "MIN_POSITIVE" => Some((ConstVal::Float(f64::from(f32::MIN_POSITIVE)), ty)),
            "RADIX" => Some((ConstVal::Int(i128::from(f32::RADIX)), TY_U32)),
            "MANTISSA_DIGITS" => Some((ConstVal::Int(i128::from(f32::MANTISSA_DIGITS)), TY_U32)),
            "DIGITS" => Some((ConstVal::Int(i128::from(f32::DIGITS)), TY_U32)),
            "MIN_EXP" => Some((ConstVal::Int(i128::from(f32::MIN_EXP)), TY_I32)),
            "MAX_EXP" => Some((ConstVal::Int(i128::from(f32::MAX_EXP)), TY_I32)),
            "MIN_10_EXP" => Some((ConstVal::Int(i128::from(f32::MIN_10_EXP)), TY_I32)),
            "MAX_10_EXP" => Some((ConstVal::Int(i128::from(f32::MAX_10_EXP)), TY_I32)),
            _ => None,
        },
        TypeKind::Float(FloatKind::F64) => match name {
            "MIN" => Some((ConstVal::Float(f64::MIN), ty)),
            "MAX" => Some((ConstVal::Float(f64::MAX), ty)),
            "INFINITY" => Some((ConstVal::Float(f64::INFINITY), ty)),
            "NEG_INFINITY" => Some((ConstVal::Float(f64::NEG_INFINITY), ty)),
            "NAN" => Some((ConstVal::Float(f64::NAN), ty)),
            "EPSILON" => Some((ConstVal::Float(f64::EPSILON), ty)),
            "MIN_POSITIVE" => Some((ConstVal::Float(f64::MIN_POSITIVE), ty)),
            "RADIX" => Some((ConstVal::Int(i128::from(f64::RADIX)), TY_U32)),
            "MANTISSA_DIGITS" => Some((ConstVal::Int(i128::from(f64::MANTISSA_DIGITS)), TY_U32)),
            "DIGITS" => Some((ConstVal::Int(i128::from(f64::DIGITS)), TY_U32)),
            "MIN_EXP" => Some((ConstVal::Int(i128::from(f64::MIN_EXP)), TY_I32)),
            "MAX_EXP" => Some((ConstVal::Int(i128::from(f64::MAX_EXP)), TY_I32)),
            "MIN_10_EXP" => Some((ConstVal::Int(i128::from(f64::MIN_10_EXP)), TY_I32)),
            "MAX_10_EXP" => Some((ConstVal::Int(i128::from(f64::MAX_10_EXP)), TY_I32)),
            _ => None,
        },
        _ => None,
    }
}

pub(super) struct EnumLayout {
    pub tag_ty: TypeId,
    pub has_payload: bool,
    pub payload_offset: u64,
    pub variants: Vec<EnumVariantInfo>,
    pub size: u64,
    pub align: u64,
    pub niche: Option<EnumNiche>,
    pub tagless_zst: bool,
}

impl Sema {
    pub(super) fn layout_enum(&self, repr: Repr, vlist: &[VariantSpec]) -> EnumLayout {
        let has_payload = vlist.iter().any(|(_, _, _, fs)| !fs.is_empty());
        let tag_ty = if (repr.is_transparent || (!repr.is_c && repr.int_tag.is_none()))
            && vlist.len() == 1
        {
            TY_UNIT
        } else {
            let tag_kind =
                choose_enum_tag_kind(repr, vlist, has_payload, self.config.target.is_windows());
            self.types.int_type(tag_kind)
        };
        let tag_size = self.types.size_of(tag_ty);
        let tag_align = self.types.align_of(tag_ty);

        if vlist.is_empty() {
            return EnumLayout {
                tag_ty,
                has_payload: false,
                payload_offset: 0,
                variants: Vec::new(),
                size: 0,
                align: 1,
                niche: None,
                tagless_zst: false,
            };
        }

        let seed_variants: Vec<EnumVariantInfo> = vlist
            .iter()
            .map(|(vname, disc, is_tuple, flist)| EnumVariantInfo {
                name: vname.clone(),
                discriminant: *disc,
                is_tuple: *is_tuple,
                fields: flist
                    .iter()
                    .map(|(fname, fty)| StructFieldInfo {
                        name: fname.clone(),
                        ty: *fty,
                        offset: 0,
                    })
                    .collect(),
                payload_size: 0,
                payload_align: 1,
            })
            .collect();

        if !has_payload {
            let al = repr
                .align
                .map_or(tag_align, |a| tag_align.max(u64::from(a)));
            return EnumLayout {
                tag_ty,
                has_payload: false,
                payload_offset: 0,
                variants: seed_variants,
                size: align_up(tag_size, al),
                align: al,
                niche: None,
                tagless_zst: false,
            };
        }

        let (payload_offset, variants, size, align, niche, tagless_zst) = self
            .types
            .layout_enum_variants(repr, tag_ty, &seed_variants);

        EnumLayout {
            tag_ty,
            has_payload: true,
            payload_offset,
            variants,
            size,
            align,
            niche,
            tagless_zst,
        }
    }
}

pub(super) fn choose_enum_tag_kind(
    repr: Repr,
    variants: &[VariantSpec],
    has_payload: bool,
    is_windows: bool,
) -> IntKind {
    if let Some(k) = repr.int_tag {
        return k;
    }
    let min_d = variants.iter().map(|v| v.1).min().unwrap_or(0);
    let max_d = variants.iter().map(|v| v.1).max().unwrap_or(0);
    if repr.is_c {
        if is_windows || (min_d >= i128::from(i32::MIN) && max_d <= i128::from(i32::MAX)) {
            return IntKind::I32;
        }
        if min_d >= 0 && max_d <= i128::from(u32::MAX) {
            return IntKind::U32;
        }
        if min_d < 0 {
            return IntKind::I64;
        }
        return IntKind::U64;
    }
    if min_d < 0 {
        if min_d >= i128::from(i8::MIN) && max_d <= i128::from(i8::MAX) {
            IntKind::I8
        } else if min_d >= i128::from(i16::MIN) && max_d <= i128::from(i16::MAX) {
            IntKind::I16
        } else if min_d >= i128::from(i32::MIN) && max_d <= i128::from(i32::MAX) {
            IntKind::I32
        } else {
            IntKind::I64
        }
    } else if max_d <= i128::from(u8::MAX) {
        IntKind::U8
    } else if max_d <= i128::from(u16::MAX) {
        IntKind::U16
    } else if max_d <= i128::from(u32::MAX) {
        IntKind::U32
    } else {
        let _ = has_payload;
        IntKind::U64
    }
}

pub(super) fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs.iter().any(|a| a.path.len() == 1 && a.path[0] == name)
}

/// The intrinsic that the function `name` declares with the attribute `rustc_intrinsic`, whose
/// value replaces the name.
pub(super) fn intrinsic_of(attrs: &[Attr], name: &str) -> Option<String> {
    let is_it = |a: &&Attr| a.path.len() == 1 && a.path[0] == "rustc_intrinsic";
    Some(match &attrs.iter().find(is_it)?.args {
        AttrArgs::EqStr(s) => s.clone(),
        _ => String::from(name),
    })
}

pub(super) fn is_test_attr(attrs: &[Attr]) -> bool {
    attrs.iter().any(|a| {
        (a.path.len() == 1 && a.path[0] == "test")
            || (a.path.last().is_some_and(|s| s == "test") && a.path.iter().any(|s| s == "prelude"))
    })
}

pub(super) fn attr_str(attrs: &[Attr], name: &str) -> Option<String> {
    for a in attrs {
        if a.path.len() == 1
            && a.path[0] == name
            && let AttrArgs::EqStr(s) = &a.args
        {
            return Some(s.clone());
        }
    }
    None
}

pub(super) fn has_export_attr(attrs: &[Attr]) -> bool {
    has_attr(attrs, "no_mangle") || attr_str(attrs, "export_name").is_some()
}

pub(super) fn compute_link_name(prefix: &str, name: &str, attrs: &[Attr], mangle: bool) -> String {
    if let Some(exp) = attr_str(attrs, "export_name") {
        return exp;
    }
    if has_attr(attrs, "no_mangle") || !mangle {
        return String::from(name);
    }
    if prefix.is_empty() {
        format!("__rs_{name}")
    } else {
        let clean: String = prefix
            .replace("::", "__")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("__rs_{clean}__{name}")
    }
}

pub(super) fn parse_repr_attrs(attrs: &[Attr]) -> Repr {
    let mut repr = Repr::default();
    for a in attrs {
        if a.path.len() == 1
            && a.path[0] == "repr"
            && let AttrArgs::List(items) = &a.args
        {
            for m in items {
                match m {
                    AttrMeta::Word(w) => match w.as_str() {
                        "C" => repr.is_c = true,
                        "transparent" => repr.is_transparent = true,
                        "packed" => {
                            repr.packed = Some(repr.packed.map_or(1, |prev| prev.min(1)));
                        }
                        other => {
                            if let Some(ik) = IntKind::from_repr_name(other) {
                                repr.int_tag = Some(ik);
                            }
                        }
                    },
                    AttrMeta::List { name, items } => {
                        if name == "packed" {
                            let p = items
                                .first()
                                .and_then(|x| match x {
                                    AttrMeta::Int(n) => Some(*n as u32),
                                    _ => None,
                                })
                                .unwrap_or(1);
                            repr.packed = Some(repr.packed.map_or(p, |prev| prev.min(p)));
                        } else if name == "align"
                            && let Some(AttrMeta::Int(n)) = items.first()
                        {
                            let a = *n as u32;
                            repr.align = Some(repr.align.map_or(a, |prev| prev.max(a)));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    repr
}

pub(super) fn parse_inline_attrs(attrs: &[Attr]) -> (bool, bool, bool) {
    let mut inline = false;
    let mut always = false;
    let mut never = false;
    for a in attrs {
        if a.path.len() == 1 && a.path[0] == "inline" {
            match &a.args {
                AttrArgs::Empty => inline = true,
                AttrArgs::List(items) => {
                    for m in items {
                        if let AttrMeta::Word(w) = m {
                            match w.as_str() {
                                "always" => {
                                    inline = true;
                                    always = true;
                                }
                                "never" => never = true,
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    (inline, always, never)
}

pub(super) fn extract_link_lib_and_kind(attrs: &[Attr]) -> Option<(String, Option<String>)> {
    extract_link_attrs(attrs).into_iter().next()
}

pub(super) fn extract_link_attrs(attrs: &[Attr]) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    for a in attrs {
        if a.path.len() == 1
            && a.path[0] == "link"
            && let AttrArgs::List(items) = &a.args
        {
            let mut name: Option<String> = None;
            let mut kind: Option<String> = None;
            for m in items {
                if let AttrMeta::NameValue { key, val } = m {
                    if key == "name" {
                        name = Some(val.clone());
                    } else if key == "kind" {
                        kind = Some(val.clone());
                    }
                }
            }
            if let Some(n) = name {
                out.push((n, kind));
            }
        }
    }
    out
}

pub(super) fn normalize_link_section(raw: String) -> String {
    if let Some((seg, rest)) = raw.split_once(',')
        && let Some(sect) = rest.split(',').next()
        && seg.starts_with("__")
        && !sect.is_empty()
        && seg.len() <= 16
        && sect.len() <= 16
        && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && sect.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return format!("{seg},{sect}");
    }
    raw
}

pub(super) fn normalize_extern_link_name(raw: String) -> String {
    if let Some(rest) = raw.strip_prefix('\x01') {
        if let Some(unpref) = rest.strip_prefix('_') {
            return unpref.to_string();
        }
        return rest.to_string();
    }
    raw
}

pub(crate) fn type_expr_has_impl_trait(te: &TypeExpr) -> bool {
    match &te.kind {
        TypeExprKind::ImplFn(_) | TypeExprKind::ImplTrait(_) => true,
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Array(inner, _) => type_expr_has_impl_trait(inner),
        TypeExprKind::Tuple(es) => es.iter().any(type_expr_has_impl_trait),
        TypeExprKind::Path { args, .. } => args
            .iter()
            .any(|a| matches!(a, GenericArg::Type(t) if type_expr_has_impl_trait(t))),
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
            params.iter().any(type_expr_has_impl_trait)
                || ret.as_deref().is_some_and(type_expr_has_impl_trait)
        }
        TypeExprKind::Qualified(__qt) => {
            let QualifiedTypeExpr { self_ty, .. } = __qt.as_ref();
            type_expr_has_impl_trait(self_ty)
        }
        _ => false,
    }
}

pub(crate) fn strip_impl_trait_to_infer(te: &TypeExpr) -> TypeExpr {
    let span = te.span;
    let kind = match &te.kind {
        TypeExprKind::ImplFn(_) | TypeExprKind::ImplTrait(_) => TypeExprKind::Infer,
        TypeExprKind::Ref { mutable, inner } => TypeExprKind::Ref {
            mutable: *mutable,
            inner: alloc::boxed::Box::new(strip_impl_trait_to_infer(inner)),
        },
        TypeExprKind::Ptr { mutable, inner } => TypeExprKind::Ptr {
            mutable: *mutable,
            inner: alloc::boxed::Box::new(strip_impl_trait_to_infer(inner)),
        },
        TypeExprKind::Slice(inner) => {
            TypeExprKind::Slice(alloc::boxed::Box::new(strip_impl_trait_to_infer(inner)))
        }
        TypeExprKind::Array(inner, len) => TypeExprKind::Array(
            alloc::boxed::Box::new(strip_impl_trait_to_infer(inner)),
            len.clone(),
        ),
        TypeExprKind::Tuple(es) => {
            TypeExprKind::Tuple(es.iter().map(strip_impl_trait_to_infer).collect())
        }
        TypeExprKind::Path { segs, args } => TypeExprKind::Path {
            segs: segs.clone(),
            args: args
                .iter()
                .map(|a| match a {
                    GenericArg::Type(t) => GenericArg::Type(strip_impl_trait_to_infer(t)),
                    other => other.clone(),
                })
                .collect(),
        },
        other => other.clone(),
    };
    TypeExpr { kind, span }
}

pub(crate) fn has_derive(attrs: &[Attr], trait_name: &str) -> bool {
    for a in attrs {
        if matches!(
            a.path.last().map(String::as_str),
            Some("derive" | "derive_const")
        ) && let AttrArgs::List(items) = &a.args
        {
            for m in items {
                if let AttrMeta::Word(w) = m
                    && (w == trait_name
                        || w.strip_suffix(trait_name)
                            .is_some_and(|p| p.ends_with("::")))
                {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn has_derive_const(attrs: &[Attr], trait_name: &str) -> bool {
    for a in attrs {
        if a.path.last().map(String::as_str) == Some("derive_const")
            && let AttrArgs::List(items) = &a.args
        {
            for m in items {
                if let AttrMeta::Word(w) = m
                    && (w == trait_name
                        || w.strip_suffix(trait_name)
                            .is_some_and(|p| p.ends_with("::")))
                {
                    return true;
                }
            }
        }
    }
    false
}
