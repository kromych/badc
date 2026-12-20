//! Trait satisfaction checking, trait method and associated-item lookup,
//! supertrait collection, and `dyn Trait` vtable / closure-shim generation.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{ClosureInfo, MonoArg, MonoFnKey, SubstEnv, TraitId, TraitImplTemplate, VtableSlot};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::const_eval::ConstVal;
use crate::rust::sema::{
    AssocTypeKeyRef, ImplTargetHead, LocalTraitMethodRef, NameHeadRef, Sema, TraitMethodKeyRef,
    TypeNameRef, TypeTraitArgsRef,
};
use crate::rust::span::Span;
use crate::rust::types::*;

impl Sema {
    /// Eagerly resolve concrete `resolved_target` on all non-generic trait impls once
    /// struct/enum/alias layouts have been finalized so `sync_trait_impl_index` can
    /// bucket them directly by `(TypeId, method_name)` for O(1) lookup.
    pub(crate) fn resolve_concrete_trait_impl_targets(&mut self) {
        let saved = core::mem::take(&mut self.subst_stack);
        let n = self.trait_impls.len();
        let mut any_resolved = false;
        for idx in 0..n {
            if self.trait_impls[idx].resolved_target.is_none()
                && self.trait_impls[idx].block.generics.is_empty()
            {
                let imp_mod = self.trait_impls[idx].mod_id;
                let block = Rc::clone(&self.trait_impls[idx].block);
                if let Ok(rt) = self.resolve_type(&block.target, imp_mod, None) {
                    self.trait_impls[idx].resolved_target = Some(rt);
                    any_resolved = true;
                }
            }
        }
        self.subst_stack = saved;
        if any_resolved || self.trait_impl_index_len > 0 {
            self.clear_trait_impl_indices();
        }
        if self.generic_impl_index_len > 0 {
            self.generic_impl_index_len = 0;
            self.generic_impl_method_index.clear();
            self.generic_impl_by_gid_method.clear();
            self.generic_impls_by_gid.clear();
            self.generic_impl_const_index.clear();
            self.generic_impl_method_cache.1.clear();
        }
    }

    pub(crate) fn clear_trait_impl_indices(&mut self) {
        self.trait_impl_index_len = 0;
        self.trait_impl_method_index.clear();
        self.trait_impl_concrete_methods.clear();
        self.trait_impl_method_by_head.clear();
        self.trait_impl_by_generic_target.clear();
        self.trait_impl_const_index.clear();
        self.trait_impl_const_by_head.clear();
        self.trait_impl_assoc_type_index.clear();
        self.trait_impl_assoc_by_head.clear();
        self.trait_impls_by_trait.clear();
        self.trait_impls_by_trait_head.clear();
        self.trait_fn_bound_blanket_impls.clear();
        self.trait_fn_bound_blanket_by_method.clear();
        self.trait_impl_method_cache.1.clear();
        self.type_impls_trait_cache.1.clear();
        self.type_impls_trait_cache_noargs.1.clear();
        self.assoc_type_cache.1.clear();
    }

    fn classify_type_expr_head(
        &self,
        te: &TypeExpr,
        mod_id: usize,
        generics: &[GenericParam],
        depth: usize,
    ) -> ImplTargetHead {
        if depth > 6 {
            return ImplTargetHead::Unresolved;
        }
        match &te.kind {
            TypeExprKind::Ref { .. } => ImplTargetHead::Ref,
            TypeExprKind::Ptr { .. } => ImplTargetHead::Ptr,
            TypeExprKind::Slice(_) => ImplTargetHead::Slice,
            TypeExprKind::Array(_, _) => ImplTargetHead::Array,
            TypeExprKind::Tuple(es) if es.is_empty() => ImplTargetHead::Concrete(TY_UNIT),
            TypeExprKind::Tuple(es) => ImplTargetHead::Tuple(es.len()),
            TypeExprKind::FnPtr { .. } => ImplTargetHead::FnPtr,
            TypeExprKind::DynTrait { .. } => ImplTargetHead::DynTrait,
            TypeExprKind::Never => ImplTargetHead::Concrete(TY_NEVER),
            TypeExprKind::Path { segs, args } => {
                if segs.last().map(String::as_str) == Some("__FnPtrImpl") && args.len() == 1 {
                    return ImplTargetHead::FnPtr;
                }
                if segs.len() == 1 && args.is_empty() {
                    let s = segs[0].as_str();
                    if let Some(prim) = match s {
                        "i8" => Some(TY_I8),
                        "i16" => Some(TY_I16),
                        "i32" => Some(TY_I32),
                        "i64" => Some(TY_I64),
                        "i128" => Some(TY_I128),
                        "isize" => Some(TY_ISIZE),
                        "u8" => Some(TY_U8),
                        "u16" => Some(TY_U16),
                        "u32" => Some(TY_U32),
                        "u64" => Some(TY_U64),
                        "u128" => Some(TY_U128),
                        "usize" => Some(TY_USIZE),
                        "f32" => Some(TY_F32),
                        "f64" => Some(TY_F64),
                        "bool" => Some(TY_BOOL),
                        "char" => Some(TY_CHAR),
                        "str" => Some(TY_STR),
                        _ => None,
                    } {
                        return ImplTargetHead::Concrete(prim);
                    }
                    if generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type { name, .. } if name == s))
                    {
                        return ImplTargetHead::Blanket;
                    }
                }
                if let Some(raw_gid) = self.resolve_generic_type_path(segs, mod_id) {
                    let gid = self.unwrap_generic_type_alias(raw_gid);
                    let tpl = &self.generic_types[gid.0 as usize];
                    match &tpl.kind {
                        super::GenericTypeKind::Struct(_)
                        | super::GenericTypeKind::Enum(_)
                        | super::GenericTypeKind::Union(_)
                        | super::GenericTypeKind::OpaqueAlias(_) => {
                            return ImplTargetHead::Generic(gid);
                        }
                        super::GenericTypeKind::Alias(rhs_te) => {
                            let h = self.classify_type_expr_head(
                                rhs_te,
                                tpl.mod_id,
                                &tpl.generics,
                                depth + 1,
                            );
                            if h != ImplTargetHead::Blanket {
                                return h;
                            }
                            return ImplTargetHead::Unresolved;
                        }
                    }
                }
                if args.is_empty()
                    && let Some(cty) = self.resolve_type_path(segs, mod_id, None)
                {
                    return ImplTargetHead::Concrete(cty);
                }
                ImplTargetHead::Unresolved
            }
            _ => ImplTargetHead::Unresolved,
        }
    }

    fn classify_impl_target_head(&self, imp: &TraitImplTemplate) -> ImplTargetHead {
        if let Some(rt) = imp.resolved_target {
            return ImplTargetHead::Concrete(rt);
        }
        if blanket_target_param(&imp.block.generics, &imp.block.target).is_some() {
            return ImplTargetHead::Blanket;
        }
        if imp.block.generics.is_empty() {
            return ImplTargetHead::Unresolved;
        }
        self.classify_type_expr_head(&imp.block.target, imp.mod_id, &imp.block.generics, 0)
    }

    pub(crate) fn secondary_head_for_ty(&self, ty: TypeId) -> Option<ImplTargetHead> {
        if let Some(&(gid, _)) = self.mono_type_origin.get(&ty) {
            return Some(ImplTargetHead::Generic(self.unwrap_generic_type_alias(gid)));
        }
        match self.types.get(ty) {
            TypeKind::Ref { .. } => Some(ImplTargetHead::Ref),
            TypeKind::Ptr { .. } => Some(ImplTargetHead::Ptr),
            TypeKind::Slice(_) => Some(ImplTargetHead::Slice),
            TypeKind::Array { .. } => Some(ImplTargetHead::Array),
            TypeKind::Tuple(t) => Some(ImplTargetHead::Tuple(t.elems.len())),
            TypeKind::FnPtr(_) => Some(ImplTargetHead::FnPtr),
            TypeKind::DynTrait(_) => Some(ImplTargetHead::DynTrait),
            _ => None,
        }
    }

    /// Check whether `concrete_ty` satisfies a given trait (either via a specific/generic
    /// `impl Trait for Target` or a blanket `impl<T: Bound> Trait for T`).
    pub(crate) fn type_implements_trait(&mut self, concrete_ty: TypeId, trait_id: TraitId) -> bool {
        self.type_implements_trait_depth(concrete_ty, trait_id, &[], 0)
    }

    pub(crate) fn type_implements_trait_with_args(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
        trait_arg_tys: &[TypeId],
    ) -> bool {
        self.type_implements_trait_depth(concrete_ty, trait_id, trait_arg_tys, 0)
    }

    pub(crate) fn collect_trait_impl_candidates(
        &self,
        trait_id: TraitId,
        concrete_ty: TypeId,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        if let Some(v) = self
            .trait_impls_by_trait_head
            .get(&(trait_id, ImplTargetHead::Concrete(concrete_ty)))
        {
            out.extend_from_slice(v);
        }
        if let Some(sh) = self.secondary_head_for_ty(concrete_ty)
            && let Some(v) = self.trait_impls_by_trait_head.get(&(trait_id, sh))
        {
            out.extend_from_slice(v);
        }
        if let Some(v) = self
            .trait_impls_by_trait_head
            .get(&(trait_id, ImplTargetHead::Unresolved))
        {
            out.extend_from_slice(v);
        }
        if let Some(v) = self
            .trait_impls_by_trait_head
            .get(&(trait_id, ImplTargetHead::Blanket))
        {
            out.extend_from_slice(v);
        }
        out
    }

    fn type_implements_trait_depth(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
        trait_arg_tys: &[TypeId],
        depth: usize,
    ) -> bool {
        if depth > 128 {
            self.trait_depth_limit_hit = true;
            return false;
        }
        if trait_arg_tys.is_empty() && self.traits[trait_id.0 as usize].decl.is_auto {
            return true;
        }
        let cur_len = self.trait_impls.len();
        let can_cache_neg = self.assoc_type_active.is_empty();
        if trait_arg_tys.is_empty() {
            if self.type_impls_trait_cache_noargs.0 != cur_len {
                if cur_len < self.type_impls_trait_cache_noargs.0 {
                    self.type_impls_trait_cache_noargs.1.clear();
                } else {
                    self.type_impls_trait_cache_noargs.1.retain(|_, v| *v);
                }
                self.type_impls_trait_cache_noargs.0 = cur_len;
            }
            let key = (concrete_ty, trait_id);
            if let Some(&cached) = self.type_impls_trait_cache_noargs.1.get(&key)
                && (cached || can_cache_neg)
            {
                return cached;
            }
            let prev_hit = self.trait_depth_limit_hit;
            self.trait_depth_limit_hit = false;
            let res = self.type_implements_trait_depth_uncached(
                concrete_ty,
                trait_id,
                trait_arg_tys,
                depth,
            );
            let hit = self.trait_depth_limit_hit;
            self.trait_depth_limit_hit = prev_hit || hit;
            if self.trait_impls.len() == cur_len && (res || (!hit && can_cache_neg)) {
                self.type_impls_trait_cache_noargs.1.insert(key, res);
            }
            return res;
        }
        if self.type_impls_trait_cache.0 != cur_len {
            if cur_len < self.type_impls_trait_cache.0 {
                self.type_impls_trait_cache.1.clear();
            } else {
                self.type_impls_trait_cache.1.retain(|_, v| *v);
            }
            self.type_impls_trait_cache.0 = cur_len;
        }
        if let Some(&cached) = self.type_impls_trait_cache.1.get(&TypeTraitArgsRef(
            concrete_ty,
            trait_id,
            trait_arg_tys,
        )) && (cached || can_cache_neg)
        {
            return cached;
        }
        let prev_hit = self.trait_depth_limit_hit;
        self.trait_depth_limit_hit = false;
        let res =
            self.type_implements_trait_depth_uncached(concrete_ty, trait_id, trait_arg_tys, depth);
        let hit = self.trait_depth_limit_hit;
        self.trait_depth_limit_hit = prev_hit || hit;
        if self.trait_impls.len() == cur_len && (res || (!hit && can_cache_neg)) {
            self.type_impls_trait_cache
                .1
                .insert((concrete_ty, trait_id, trait_arg_tys.to_vec()), res);
        }
        res
    }

    fn type_implements_trait_depth_uncached(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
        trait_arg_tys: &[TypeId],
        depth: usize,
    ) -> bool {
        if (trait_id.0 as usize) < self.traits.len()
            && self.traits[trait_id.0 as usize].decl.is_alias
        {
            let (tmod, supers) = {
                let tr = &self.traits[trait_id.0 as usize];
                (tr.mod_id, tr.decl.supertraits.clone())
            };
            let mut all_ok = true;
            for sp in &supers {
                if let Some(last) = sp.last()
                    && matches!(
                        last.as_str(),
                        "Sized" | "?Sized" | "Copy" | "Clone" | "Send" | "Sync" | "Unpin" | "Eq"
                    )
                {
                    continue;
                }
                if let Some(stid) = self.resolve_trait_path(sp, tmod)
                    && !self.type_implements_trait_depth(concrete_ty, stid, &[], depth + 1)
                {
                    all_ok = false;
                    break;
                }
            }
            if all_ok {
                return true;
            }
        }
        if let TypeKind::DynTrait(dt) = self.types.get(concrete_ty).clone()
            && dt.trait_id < self.traits.len()
            && self
                .collect_supertraits(TraitId(dt.trait_id as u32))
                .contains(&trait_id)
        {
            return true;
        }
        if self.async_futures.contains_key(&concrete_ty)
            && (Some(trait_id) == self.core_future_trait_id()
                || Some(trait_id) == self.drop_trait_id())
        {
            return true;
        }
        if trait_arg_tys.is_empty()
            && self
                .local_trait_impl_methods
                .keys()
                .any(|(ty, tid, _)| *ty == concrete_ty && *tid == trait_id)
        {
            return true;
        }
        self.sync_trait_impl_index();
        let idxs = self.collect_trait_impl_candidates(trait_id, concrete_ty);
        if idxs.is_empty() {
            return false;
        }
        for idx in idxs {
            if let Some(rt) = self.trait_impls[idx].resolved_target {
                if rt == concrete_ty {
                    if trait_arg_tys.is_empty() {
                        return true;
                    }
                    let imp_mod = self.trait_impls[idx].mod_id;
                    let block = Rc::clone(&self.trait_impls[idx].block);
                    let imp_targs = block
                        .trait_path
                        .as_ref()
                        .map_or(&[][..], |(_, a)| a.as_slice());
                    if self
                        .match_impl_target_with_trait_args(
                            &block.generics,
                            &block.target,
                            concrete_ty,
                            Some(trait_id),
                            imp_targs,
                            trait_arg_tys,
                            imp_mod,
                        )
                        .is_some()
                    {
                        return true;
                    }
                }
                continue;
            }
            if self.trait_impls[idx].block.generics.is_empty() {
                let imp_mod = self.trait_impls[idx].mod_id;
                let block = Rc::clone(&self.trait_impls[idx].block);
                let saved = core::mem::take(&mut self.subst_stack);
                let resolved = self.resolve_type(&block.target, imp_mod, None).ok();
                self.subst_stack = saved;
                if let Some(rt) = resolved {
                    self.trait_impls[idx].resolved_target = Some(rt);
                    if rt == concrete_ty {
                        if trait_arg_tys.is_empty() {
                            return true;
                        }
                        let imp_targs = block
                            .trait_path
                            .as_ref()
                            .map_or(&[][..], |(_, a)| a.as_slice());
                        if self
                            .match_impl_target_with_trait_args_where(
                                &block.generics,
                                &block.target,
                                concrete_ty,
                                Some(trait_id),
                                imp_targs,
                                trait_arg_tys,
                                &block.where_assoc_bounds,
                                &block.where_trait_bounds,
                                imp_mod,
                                false,
                            )
                            .is_some()
                        {
                            return true;
                        }
                    }
                    continue;
                }
            }
            let imp_mod = self.trait_impls[idx].mod_id;
            let block = Rc::clone(&self.trait_impls[idx].block);
            let imp_gens = &block.generics;
            let imp_target = &block.target;
            let imp_targs = block
                .trait_path
                .as_ref()
                .map_or(&[][..], |(_, a)| a.as_slice());
            if let Some(pname) = blanket_target_param(imp_gens, imp_target) {
                let mut inf_t = BTreeMap::new();
                let mut inf_c = BTreeMap::new();
                inf_t.insert(String::from(pname), concrete_ty);
                if !trait_arg_tys.is_empty() {
                    for (ga, &aty) in imp_targs.iter().zip(trait_arg_tys.iter()) {
                        if let GenericArg::Type(te) = ga {
                            self.unify_type_expr(
                                te, aty, imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                            );
                        }
                    }
                }
                self.deduce_assoc_bounds(imp_gens, imp_mod, &mut inf_t, &mut inf_c);
                let subst = SubstEnv {
                    types: inf_t,
                    consts: inf_c,
                    ..SubstEnv::default()
                };
                let mut targs_ok = true;
                if !trait_arg_tys.is_empty() {
                    self.push_subst(subst.clone());
                    for (i, &aty) in trait_arg_tys.iter().enumerate() {
                        if let Some(ga) = imp_targs.get(i) {
                            if let GenericArg::Type(te) = ga
                                && self.resolve_type(te, imp_mod, Some(concrete_ty)).ok()
                                    != Some(aty)
                            {
                                targs_ok = false;
                                break;
                            }
                        } else if let Some(GenericParam::Type {
                            default: Some(def_te),
                            ..
                        }) = self.traits[trait_id.0 as usize]
                            .decl
                            .generics
                            .get(i)
                            .cloned()
                        {
                            let tmod = self.traits[trait_id.0 as usize].mod_id;
                            if self.resolve_type(&def_te, tmod, Some(concrete_ty)).ok() != Some(aty)
                            {
                                targs_ok = false;
                                break;
                            }
                        } else {
                            targs_ok = false;
                            break;
                        }
                    }
                    self.pop_subst();
                }
                if targs_ok
                    && self.satisfies_param_bounds(
                        concrete_ty,
                        pname,
                        imp_gens,
                        Some(&subst),
                        imp_mod,
                        Some(concrete_ty),
                        depth + 1,
                    )
                    && self.satisfies_subst_bounds_for_self(
                        &subst,
                        imp_gens,
                        imp_mod,
                        Some(concrete_ty),
                        depth + 1,
                    )
                    && self.satisfies_where_trait_bounds(
                        &subst,
                        imp_gens,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        depth + 1,
                    )
                {
                    return true;
                }
            } else if let Some(subst) = self.match_impl_target_with_trait_args_where(
                imp_gens,
                imp_target,
                concrete_ty,
                Some(trait_id),
                imp_targs,
                trait_arg_tys,
                &block.where_assoc_bounds,
                &block.where_trait_bounds,
                imp_mod,
                trait_arg_tys.is_empty() && !imp_targs.is_empty(),
            ) {
                let sb_ok = self.satisfies_subst_bounds_for_self(
                    &subst,
                    imp_gens,
                    imp_mod,
                    Some(concrete_ty),
                    depth + 1,
                );
                let wb_ok = sb_ok
                    && self.satisfies_where_trait_bounds(
                        &subst,
                        imp_gens,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        depth + 1,
                    );
                if wb_ok {
                    return true;
                }
            }
        }
        if let Some(&underlying) = self.opaque_alias_underlying.get(&concrete_ty)
            && self.type_implements_trait_depth(underlying, trait_id, trait_arg_tys, depth + 1)
        {
            return true;
        }
        false
    }

    pub(crate) fn satisfies_subst_bounds(
        &mut self,
        subst: &SubstEnv,
        generics: &[GenericParam],
        mod_id: usize,
        depth: usize,
    ) -> bool {
        self.satisfies_subst_bounds_for_self(subst, generics, mod_id, None, depth)
    }

    pub(crate) fn satisfies_subst_bounds_for_self(
        &mut self,
        subst: &SubstEnv,
        generics: &[GenericParam],
        mod_id: usize,
        impl_self_ty: Option<TypeId>,
        depth: usize,
    ) -> bool {
        for (pname, &ty) in &subst.types {
            if !self.satisfies_param_bounds(
                ty,
                pname,
                generics,
                Some(subst),
                mod_id,
                impl_self_ty,
                depth,
            ) {
                return false;
            }
        }
        true
    }

    fn type_expr_has_assoc_proj(te: &TypeExpr) -> bool {
        match &te.kind {
            TypeExprKind::Qualified { .. } => true,
            TypeExprKind::Path { segs, args } => {
                segs.len() >= 2
                    || args.iter().any(
                        |ga| matches!(ga, GenericArg::Type(t) if Self::type_expr_has_assoc_proj(t)),
                    )
            }
            TypeExprKind::Ref { inner, .. }
            | TypeExprKind::Ptr { inner, .. }
            | TypeExprKind::Slice(inner)
            | TypeExprKind::Array(inner, _) => Self::type_expr_has_assoc_proj(inner),
            TypeExprKind::Tuple(elems) => elems.iter().any(Self::type_expr_has_assoc_proj),
            TypeExprKind::FnPtr { params, ret, .. } => {
                params.iter().any(Self::type_expr_has_assoc_proj)
                    || ret.as_deref().is_some_and(Self::type_expr_has_assoc_proj)
            }
            TypeExprKind::DynTrait {
                args,
                assoc_bindings,
                ..
            } => {
                args.iter().any(
                    |ga| matches!(ga, GenericArg::Type(t) if Self::type_expr_has_assoc_proj(t)),
                ) || assoc_bindings
                    .iter()
                    .any(|(_, t)| Self::type_expr_has_assoc_proj(t))
            }
            TypeExprKind::ImplTrait {
                bound_args,
                assoc_bounds,
                ..
            } => {
                bound_args.iter().any(|(_, args)| {
                    args.iter().any(
                        |ga| matches!(ga, GenericArg::Type(t) if Self::type_expr_has_assoc_proj(t)),
                    )
                }) || assoc_bounds
                    .iter()
                    .any(|(_, _, t)| Self::type_expr_has_assoc_proj(t))
            }
            TypeExprKind::ImplFn(fb) => {
                fb.params.iter().any(Self::type_expr_has_assoc_proj)
                    || fb
                        .ret
                        .as_deref()
                        .is_some_and(Self::type_expr_has_assoc_proj)
            }
            TypeExprKind::Never | TypeExprKind::Infer => false,
        }
    }

    pub(crate) fn satisfies_where_trait_bounds(
        &mut self,
        subst: &SubstEnv,
        generics: &[GenericParam],
        where_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        mod_id: usize,
        self_ty: Option<TypeId>,
        depth: usize,
    ) -> bool {
        if where_bounds.is_empty() || depth > 44 {
            return true;
        }
        let mut bound_subst_opt: Option<SubstEnv> = None;
        if subst.trait_bound_args.is_empty()
            && !generics.is_empty()
            && where_bounds.iter().any(|(lhs, _, args)| {
                Self::type_expr_has_assoc_proj(lhs)
                    || args.iter().any(
                        |ga| matches!(ga, GenericArg::Type(t) if Self::type_expr_has_assoc_proj(t)),
                    )
            })
        {
            let mut bs = subst.clone();
            self.bind_generic_trait_bound_args(generics, mod_id, self_ty, &mut bs);
            bound_subst_opt = Some(bs);
        }
        let eff_subst = bound_subst_opt.as_ref().unwrap_or(subst);
        for (lhs_te, bpath, explicit_args) in where_bounds {
            if let Some(last) = bpath.last()
                && matches!(
                    last.as_str(),
                    "Sized"
                        | "?Sized"
                        | "Copy"
                        | "Clone"
                        | "Send"
                        | "Sync"
                        | "Unpin"
                        | "Eq"
                        | "TryInto"
                        | "Into"
                        | "PartialEq"
                        | "From"
                        | "TryFrom"
                        | "Debug"
                        | "Display"
                        | "Default"
                        | "Hash"
                        | "Ord"
                        | "PartialOrd"
                        | "Fn"
                        | "FnMut"
                        | "FnOnce"
                        | "AsyncFn"
                        | "AsyncFnMut"
                        | "AsyncFnOnce"
                        | "UnwindSafe"
                        | "RefUnwindSafe"
                        | "Freeze"
                        | "Any"
                        | "Error"
                        | "Drop"
                )
            {
                continue;
            }
            let Some(btid) = self.resolve_trait_path(bpath, mod_id) else {
                continue;
            };
            if explicit_args.is_empty() && self.traits[btid.0 as usize].decl.is_auto {
                continue;
            }
            let saved = core::mem::take(&mut self.subst_stack);
            self.subst_stack.push(eff_subst.clone());
            let lhs_res = self.resolve_type(lhs_te, mod_id, self_ty);
            let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
            let mut arg_tys = Vec::new();
            let mut args_ok = true;
            if !explicit_args.is_empty() {
                for (gidx, ga) in explicit_args.iter().enumerate() {
                    if matches!(tr_gens.get(gidx), Some(GenericParam::Const { .. })) {
                        continue;
                    }
                    if let GenericArg::Type(te) = ga {
                        if let Ok(t) = self.resolve_type(te, mod_id, self_ty) {
                            arg_tys.push(t);
                        } else {
                            args_ok = false;
                            break;
                        }
                    }
                }
            }
            self.subst_stack = saved;
            let Ok(lhs_ty) = lhs_res else {
                continue;
            };
            if self_ty == Some(lhs_ty) {
                continue;
            }
            if !args_ok {
                arg_tys.clear();
            }
            if !self.type_implements_trait_depth(lhs_ty, btid, &arg_tys, depth) {
                return false;
            }
        }
        true
    }

    pub(crate) fn peel_fn_wrappers(&self, mut ty: TypeId) -> TypeId {
        for _ in 0..8 {
            if let Some(inner) = self
                .box_inner_ty(ty)
                .or_else(|| self.rc_inner_ty(ty))
                .or_else(|| self.types.deref_inner(ty))
            {
                ty = inner;
            } else {
                break;
            }
        }
        ty
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn satisfies_param_bounds(
        &mut self,
        concrete_ty: TypeId,
        pname: &str,
        generics: &[GenericParam],
        subst: Option<&SubstEnv>,
        mod_id: usize,
        impl_self_ty: Option<TypeId>,
        depth: usize,
    ) -> bool {
        let self_for_resolve = impl_self_ty.or(Some(concrete_ty));
        let Some((bounds, bound_args, assoc_bounds, fn_bound_opt)) =
            generics.iter().find_map(|g| match g {
                GenericParam::Type {
                    name,
                    trait_bounds,
                    trait_bound_args,
                    assoc_bounds,
                    fn_bound,
                    ..
                } if name == pname => Some((
                    trait_bounds.clone(),
                    trait_bound_args.clone(),
                    assoc_bounds.clone(),
                    fn_bound.clone(),
                )),
                _ => None,
            })
        else {
            return true;
        };
        if let Some(ref fb) = fn_bound_opt {
            let fn_inner = self.peel_fn_wrappers(concrete_ty);
            let actual_params: Option<Vec<TypeId>> = self
                .closures
                .get(&concrete_ty)
                .or_else(|| self.closures.get(&fn_inner))
                .map(|ci| ci.params.clone())
                .or_else(|| match self.types.get(concrete_ty) {
                    TypeKind::FnPtr(fp) => Some(fp.params.clone()),
                    TypeKind::DynTrait(dt) => dt.fn_sig.as_ref().map(|(ps, _)| ps.clone()),
                    _ => None,
                })
                .or_else(|| match self.types.get(fn_inner) {
                    TypeKind::FnPtr(fp) => Some(fp.params.clone()),
                    TypeKind::DynTrait(dt) => dt.fn_sig.as_ref().map(|(ps, _)| ps.clone()),
                    _ => None,
                });
            let Some(actual_params) = actual_params else {
                return false;
            };
            if actual_params.len() != fb.params.len() {
                return false;
            }
            if let Some(s) = subst {
                self.push_subst(s.clone());
            }
            let mut params_ok = true;
            for (&ap, ep_te) in actual_params.iter().zip(fb.params.iter()) {
                let mentions_generic = generics.iter().any(|gp| match gp {
                    GenericParam::Type { name, .. } | GenericParam::Const { name, .. } => {
                        crate::rust::sema::body::ast_util::type_expr_mentions_ident(ep_te, name)
                    }
                });
                if !mentions_generic
                    && let Ok(ep_ty) = self.resolve_type(ep_te, mod_id, self_for_resolve)
                    && ap != ep_ty
                {
                    params_ok = false;
                    break;
                }
            }
            if subst.is_some() {
                self.pop_subst();
            }
            if !params_ok {
                return false;
            }
        }
        if self.types.is_unsized(concrete_ty)
            && !bounds
                .iter()
                .any(|b| b.last().map(String::as_str) == Some("?Sized"))
        {
            return false;
        }
        for bpath in bounds {
            let explicit_args = bound_args
                .iter()
                .find(|(tp, _)| tp == &bpath)
                .map(|(_, gargs)| gargs.as_slice())
                .unwrap_or(&[]);
            if let Some(last) = bpath.last()
                && (matches!(
                    last.as_str(),
                    "Sized"
                        | "?Sized"
                        | "Copy"
                        | "Clone"
                        | "Send"
                        | "Sync"
                        | "Unpin"
                        | "Eq"
                        | "TryInto"
                ) || (last.as_str() == "Into" && explicit_args.is_empty())
                    || (last.as_str() == "PartialEq" && explicit_args.is_empty()))
            {
                continue;
            }
            if bpath.last().map(String::as_str) == Some("Into") && explicit_args.len() == 1 {
                if let GenericArg::Type(te) = &explicit_args[0] {
                    if let Some(s) = subst {
                        self.push_subst(s.clone());
                    }
                    let target_res = self.resolve_type(te, mod_id, self_for_resolve);
                    if subst.is_some() {
                        self.pop_subst();
                    }
                    if let Ok(target_ty) = target_res {
                        if target_ty == concrete_ty {
                            continue;
                        }
                        let from_ok = self.core_trait_id("convert", "From").is_some_and(|ftid| {
                            self.type_implements_trait_depth(target_ty, ftid, &[concrete_ty], depth)
                        });
                        let into_ok = !from_ok
                            && self.resolve_trait_path(&bpath, mod_id).is_some_and(|itid| {
                                self.type_implements_trait_depth(
                                    concrete_ty,
                                    itid,
                                    &[target_ty],
                                    depth,
                                )
                            });
                        if from_ok || into_ok {
                            continue;
                        }
                        return false;
                    }
                }
                continue;
            }
            let Some(btid) = self.resolve_trait_path(&bpath, mod_id) else {
                return false;
            };
            let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
            let mut arg_tys = Vec::new();
            if !explicit_args.is_empty() {
                if let Some(s) = subst {
                    let needs_bounds = s.trait_bound_args.is_empty()
                        && !generics.is_empty()
                        && explicit_args.iter().any(|ga| {
                            matches!(ga, GenericArg::Type(t) if Self::type_expr_has_assoc_proj(t))
                        });
                    if needs_bounds {
                        let mut bs = s.clone();
                        self.bind_generic_trait_bound_args(
                            generics,
                            mod_id,
                            self_for_resolve,
                            &mut bs,
                        );
                        self.push_subst(bs);
                    } else {
                        self.push_subst(s.clone());
                    }
                }
                let mut ok_all = true;
                for (gidx, ga) in explicit_args.iter().enumerate() {
                    if matches!(tr_gens.get(gidx), Some(GenericParam::Const { .. })) {
                        continue;
                    }
                    if let GenericArg::Type(te) = ga {
                        if let Ok(t) = self.resolve_type(te, mod_id, self_for_resolve) {
                            arg_tys.push(t);
                        } else {
                            ok_all = false;
                            break;
                        }
                    }
                }
                if subst.is_some() {
                    self.pop_subst();
                }
                if !ok_all {
                    if bpath.last().map(String::as_str) == Some("PartialEq") {
                        continue;
                    }
                    arg_tys.clear();
                }
            }
            if !self.type_implements_trait_depth(concrete_ty, btid, &arg_tys, depth) {
                return false;
            }
        }
        if !assoc_bounds.is_empty() {
            let mut local_subst = subst.cloned().unwrap_or_default();
            local_subst.types.insert(String::from(pname), concrete_ty);
            if local_subst.trait_bound_args.is_empty() {
                self.bind_generic_trait_bound_args(
                    generics,
                    mod_id,
                    self_for_resolve,
                    &mut local_subst,
                );
            }
            for (tpath, aname, rhs_te) in &assoc_bounds {
                let mentions_unbound = generics.iter().any(|gp| match gp {
                    GenericParam::Type { name, .. } => {
                        !local_subst.types.contains_key(name)
                            && crate::rust::sema::body::ast_util::type_expr_mentions_ident(
                                rhs_te, name,
                            )
                    }
                    GenericParam::Const { name, .. } => {
                        !local_subst.consts.contains_key(name)
                            && crate::rust::sema::body::ast_util::type_expr_mentions_ident(
                                rhs_te, name,
                            )
                    }
                });
                if mentions_unbound {
                    continue;
                }
                self.push_subst(local_subst.clone());
                let exp_res = self.resolve_type(rhs_te, mod_id, self_for_resolve);
                self.pop_subst();
                let Ok(exp_ty) = exp_res else {
                    continue;
                };
                let req_tid = self.resolve_trait_path(tpath, mod_id);
                let explicit_args = bound_args
                    .iter()
                    .find(|(tp, _)| tp == tpath)
                    .map(|(_, gargs)| gargs.as_slice())
                    .unwrap_or(&[]);
                let mut assoc_trait_arg_tys = Vec::new();
                if !explicit_args.is_empty() {
                    let tr_gens = req_tid
                        .map(|tid| self.traits[tid.0 as usize].decl.generics.clone())
                        .unwrap_or_default();
                    self.push_subst(local_subst.clone());
                    let mut ok_all = true;
                    for (gidx, ga) in explicit_args.iter().enumerate() {
                        if matches!(tr_gens.get(gidx), Some(GenericParam::Const { .. })) {
                            continue;
                        }
                        if let GenericArg::Type(te) = ga {
                            if let Ok(t) = self.resolve_type(te, mod_id, Some(concrete_ty)) {
                                assoc_trait_arg_tys.push(t);
                            } else {
                                ok_all = false;
                                break;
                            }
                        }
                    }
                    self.pop_subst();
                    if !ok_all {
                        continue;
                    }
                }
                if let Some(actual_ty) = self.resolve_assoc_type_with_args(
                    concrete_ty,
                    req_tid,
                    &assoc_trait_arg_tys,
                    aname,
                    &[],
                    mod_id,
                    Some(concrete_ty),
                    Span::DUMMY,
                ) && actual_ty != exp_ty
                    && !(actual_ty == TY_NEVER
                        && req_tid == self.core_future_trait_id()
                        && aname == "Output")
                {
                    return false;
                }
            }
        }
        true
    }

    /// Find a trait `impl` (specific, generic, or blanket) matching `target_ty` that provides
    /// `method` (either directly in the impl block or via a default method on the trait).
    pub(crate) fn find_trait_impl_method(
        &mut self,
        target_ty: TypeId,
        method: &str,
        required_trait: Option<TraitId>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        self.find_trait_impl_method_with_trait_args(target_ty, method, required_trait, &[])
    }

    pub(crate) fn find_trait_impl_method_with_trait_args(
        &mut self,
        target_ty: TypeId,
        method: &str,
        required_trait: Option<TraitId>,
        trait_arg_tys: &[TypeId],
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        self.find_trait_impl_method_ex(target_ty, method, required_trait, trait_arg_tys, false)
    }

    pub(crate) fn sync_trait_impl_index(&mut self) {
        let cur_len = self.trait_impls.len();
        if self.trait_impl_index_len == cur_len {
            return;
        }
        if self.trait_impl_index_len > cur_len {
            self.clear_trait_impl_indices();
        }
        let saved_subst = core::mem::take(&mut self.subst_stack);
        for idx in self.trait_impl_index_len..cur_len {
            let imp = &self.trait_impls[idx];
            let target_head = self.classify_impl_target_head(imp);
            let is_fn_bound_blanket = imp.resolved_target.is_none()
                && matches!(
                    &imp.block.target.kind,
                    TypeExprKind::Path {
                        segs: tsegs,
                        args: targs,
                    } if tsegs.len() == 1
                        && targs.is_empty()
                        && imp.block.generics.iter().any(|g| {
                            matches!(
                                g,
                                GenericParam::Type {
                                    name,
                                    fn_bound: Some(_),
                                    ..
                                } if name == &tsegs[0]
                            )
                        })
                );
            if let Some(tid) = imp.trait_id {
                self.trait_impls_by_trait.entry(tid).or_default().push(idx);
                self.trait_impls_by_trait_head
                    .entry((tid, target_head))
                    .or_default()
                    .push(idx);
                if is_fn_bound_blanket {
                    self.trait_fn_bound_blanket_impls
                        .entry(tid)
                        .or_default()
                        .push(idx);
                }
            }
            let target_gid = imp
                .resolved_target
                .and_then(|rt| self.mono_type_origin.get(&rt).map(|(g, _)| *g))
                .or_else(|| match &imp.block.target.kind {
                    TypeExprKind::Path { segs: tsegs, .. } => self
                        .resolve_generic_type_path(tsegs, imp.mod_id)
                        .map(|g| self.unwrap_generic_type_alias(g)),
                    _ => None,
                })
                .map(|g| self.unwrap_generic_type_alias(g));
            let bucket: u8 = if imp.resolved_target.is_some() || imp.block.generics.is_empty() {
                0
            } else if blanket_target_param(&imp.block.generics, &imp.block.target).is_some() {
                2
            } else {
                1
            };
            let is_blanket = bucket == 2;
            let mut mnames: Vec<String> = Vec::new();
            let mut cnames: Vec<String> = Vec::new();
            let mut tnames: Vec<String> = Vec::new();
            for it in &imp.block.items {
                match &it.kind {
                    ItemKind::Fn(f) if !mnames.contains(&f.name) => {
                        mnames.push(f.name.clone());
                    }
                    ItemKind::Const(c) if !cnames.contains(&c.name) => {
                        cnames.push(c.name.clone());
                    }
                    ItemKind::TypeAlias { name, .. } if !tnames.contains(name) => {
                        tnames.push(name.clone());
                    }
                    _ => {}
                }
            }
            if let Some(tid) = imp.trait_id {
                for it in &self.traits[tid.0 as usize].decl.items {
                    match it {
                        TraitItem::Fn(f) if !mnames.contains(&f.name) => {
                            mnames.push(f.name.clone());
                        }
                        TraitItem::Const {
                            name,
                            default: Some(_),
                            ..
                        } if !cnames.contains(name) => {
                            cnames.push(name.clone());
                        }
                        TraitItem::Type {
                            name,
                            default: Some(_),
                            ..
                        } if !tnames.contains(name) => {
                            tnames.push(name.clone());
                        }
                        _ => {}
                    }
                }
            }
            let resolved_target = imp.resolved_target;
            for mname in mnames {
                if let Some(tgid) = target_gid {
                    self.trait_impl_by_generic_target
                        .entry((tgid, mname.clone()))
                        .or_default()
                        .push(idx);
                }
                if is_fn_bound_blanket {
                    self.trait_fn_bound_blanket_by_method
                        .entry(mname.clone())
                        .or_default()
                        .push(idx);
                }
                if bucket == 0
                    && let Some(rt) = resolved_target
                {
                    self.trait_impl_concrete_methods
                        .entry((rt, mname))
                        .or_default()
                        .push(idx);
                } else {
                    if bucket == 1 {
                        self.trait_impl_method_by_head
                            .entry((mname.clone(), target_head))
                            .or_default()
                            .push(idx);
                    }
                    let entry = self.trait_impl_method_index.entry(mname).or_default();
                    match bucket {
                        0 => entry.0.push(idx),
                        1 => entry.1.push(idx),
                        _ => entry.2.push(idx),
                    }
                }
            }
            for cname in cnames {
                if !is_blanket {
                    self.trait_impl_const_by_head
                        .entry((cname.clone(), target_head))
                        .or_default()
                        .push(idx);
                }
                let entry = self.trait_impl_const_index.entry(cname).or_default();
                if is_blanket {
                    entry.1.push(idx);
                } else {
                    entry.0.push(idx);
                }
            }
            for tname in tnames {
                if !is_blanket {
                    self.trait_impl_assoc_by_head
                        .entry((tname.clone(), target_head))
                        .or_default()
                        .push(idx);
                }
                let entry = self.trait_impl_assoc_type_index.entry(tname).or_default();
                if is_blanket {
                    entry.1.push(idx);
                } else {
                    entry.0.push(idx);
                }
            }
        }
        self.subst_stack = saved_subst;
        self.trait_impl_index_len = cur_len;
    }

    pub(crate) fn find_trait_impl_method_ex(
        &mut self,
        target_ty: TypeId,
        method: &str,
        required_trait: Option<TraitId>,
        trait_arg_tys: &[TypeId],
        require_self: bool,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        self.sync_trait_impl_index();
        let cur_len = self.trait_impls.len();
        if self.trait_impl_method_cache.0 != cur_len {
            self.trait_impl_method_cache.1.clear();
            self.trait_impl_method_cache.0 = cur_len;
        }
        if let Some(cached) = self.trait_impl_method_cache.1.get(&TraitMethodKeyRef(
            target_ty,
            method,
            required_trait,
            trait_arg_tys,
            require_self,
        )) {
            let (idx, subst) = cached.as_ref()?;
            let (fdecl, fattrs, fn_mod, fn_file) =
                self.lookup_trait_impl_or_default_method(&self.trait_impls[*idx], method)?;
            return Some((*idx, subst.clone(), fdecl, fattrs, fn_mod, fn_file));
        }
        let res = self.find_trait_impl_method_ex_uncached(
            target_ty,
            method,
            required_trait,
            trait_arg_tys,
            require_self,
        );
        if self.trait_impls.len() == cur_len {
            let val = res.as_ref().map(|(idx, subst, ..)| (*idx, subst.clone()));
            self.trait_impl_method_cache.1.insert(
                (
                    target_ty,
                    String::from(method),
                    required_trait,
                    trait_arg_tys.to_vec(),
                    require_self,
                ),
                val,
            );
        }
        res
    }

    fn find_trait_impl_method_ex_uncached(
        &mut self,
        target_ty: TypeId,
        method: &str,
        required_trait: Option<TraitId>,
        trait_arg_tys: &[TypeId],
        require_self: bool,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        let mut concrete_idxs = self
            .trait_impl_concrete_methods
            .get(&TypeNameRef(target_ty, method))
            .cloned()
            .unwrap_or_default();
        let (unresolved_concrete, blanket_idxs) = self
            .trait_impl_method_index
            .get(method)
            .map(|(u, _, b)| (u.clone(), b.clone()))
            .unwrap_or_default();
        if !unresolved_concrete.is_empty() {
            concrete_idxs.extend(unresolved_concrete);
        }
        let mut generic_idxs = Vec::new();
        if let Some(v) = self
            .trait_impl_method_by_head
            .get(&NameHeadRef(method, ImplTargetHead::Concrete(target_ty)))
        {
            generic_idxs.extend_from_slice(v);
        }
        if let Some(sh) = self.secondary_head_for_ty(target_ty)
            && let Some(v) = self.trait_impl_method_by_head.get(&NameHeadRef(method, sh))
        {
            generic_idxs.extend_from_slice(v);
        }
        if let Some(v) = self
            .trait_impl_method_by_head
            .get(&NameHeadRef(method, ImplTargetHead::Unresolved))
        {
            generic_idxs.extend_from_slice(v);
        }
        if concrete_idxs.is_empty() && generic_idxs.is_empty() && blanket_idxs.is_empty() {
            return None;
        }
        type TraitMethodMatch = (usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId);
        // Pass 1a: concrete non-generic trait impls (including resolved local derives).
        // Pass 1b: generic non-blanket trait impls (e.g. `impl<T> Debug for &T`).
        for (concrete_only, idxs) in [(true, &concrete_idxs), (false, &generic_idxs)] {
            let mut best_generic: Option<((bool, usize), TraitMethodMatch)> = None;
            for &idx in idxs {
                let imp_ref = &self.trait_impls[idx];
                if let Some(rt) = required_trait
                    && imp_ref.trait_id != Some(rt)
                {
                    continue;
                }
                if let Some(rt) = imp_ref.resolved_target {
                    if rt != target_ty {
                        continue;
                    }
                } else if imp_ref.block.generics.is_empty() {
                    let target_te = imp_ref.block.target.clone();
                    let imp_mod = imp_ref.mod_id;
                    let saved = core::mem::take(&mut self.subst_stack);
                    let resolved = self.resolve_type(&target_te, imp_mod, None).ok();
                    self.subst_stack = saved;
                    if let Some(rt) = resolved {
                        self.trait_impls[idx].resolved_target = Some(rt);
                        if rt != target_ty {
                            continue;
                        }
                    }
                }
                let imp_ref = &self.trait_impls[idx];
                let imp_resolved = imp_ref.resolved_target;
                let imp_trait_id = imp_ref.trait_id;
                let imp_mod = imp_ref.mod_id;
                let block = Rc::clone(&imp_ref.block);
                let imp_gens = &block.generics;
                let imp_target = &block.target;
                let trait_args = block
                    .trait_path
                    .as_ref()
                    .map_or(&[][..], |(_, a)| a.as_slice());
                let (matched, is_exact_match) = if let Some(rt) = imp_resolved
                    && imp_gens.is_empty()
                {
                    if rt == target_ty {
                        let mut args_ok = true;
                        if !trait_arg_tys.is_empty() {
                            let saved_subst = core::mem::take(&mut self.subst_stack);
                            for (i, &aty) in trait_arg_tys.iter().enumerate() {
                                if let Some(ga) = trait_args.get(i) {
                                    if let GenericArg::Type(te) = ga
                                        && self.resolve_type(te, imp_mod, Some(target_ty)).ok()
                                            != Some(aty)
                                    {
                                        args_ok = false;
                                        break;
                                    }
                                } else if let Some(tid) = imp_trait_id
                                    && let Some(GenericParam::Type {
                                        default: Some(def_te),
                                        ..
                                    }) =
                                        self.traits[tid.0 as usize].decl.generics.get(i).cloned()
                                {
                                    let tmod = self.traits[tid.0 as usize].mod_id;
                                    if self.resolve_type(&def_te, tmod, Some(target_ty)).ok()
                                        != Some(aty)
                                    {
                                        args_ok = false;
                                        break;
                                    }
                                } else {
                                    args_ok = false;
                                    break;
                                }
                            }
                            self.subst_stack = saved_subst;
                        }
                        (args_ok.then(SubstEnv::default), true)
                    } else {
                        (None, true)
                    }
                } else if let Some(subst) = self.match_impl_target_with_trait_args_where(
                    imp_gens,
                    imp_target,
                    target_ty,
                    imp_trait_id,
                    trait_args,
                    trait_arg_tys,
                    &block.where_assoc_bounds,
                    &block.where_trait_bounds,
                    imp_mod,
                    false,
                ) && self.satisfies_subst_bounds_for_self(
                    &subst,
                    imp_gens,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) && self.satisfies_where_trait_bounds(
                    &subst,
                    imp_gens,
                    &block.where_trait_bounds,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) {
                    (Some(subst), true)
                } else if trait_arg_tys.is_empty()
                    && !trait_args.is_empty()
                    && let Some(subst) = self.match_impl_target_with_trait_args_where(
                        imp_gens,
                        imp_target,
                        target_ty,
                        imp_trait_id,
                        trait_args,
                        trait_arg_tys,
                        &block.where_assoc_bounds,
                        &block.where_trait_bounds,
                        imp_mod,
                        true,
                    )
                    && self.satisfies_subst_bounds_for_self(
                        &subst,
                        imp_gens,
                        imp_mod,
                        Some(target_ty),
                        1,
                    )
                    && self.satisfies_where_trait_bounds(
                        &subst,
                        imp_gens,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(target_ty),
                        1,
                    )
                {
                    (Some(subst), false)
                } else {
                    (None, true)
                };
                if let Some(mut subst) = matched
                    && let Some((fdecl, fattrs, fn_mod, fn_file)) =
                        self.lookup_trait_impl_or_default_method(&self.trait_impls[idx], method)
                    && (!require_self
                        || matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })))
                {
                    let is_default =
                        self.trait_impl_uses_default_method(&self.trait_impls[idx], method);
                    self.bind_trait_impl_header_type_args_ex(
                        imp_gens,
                        imp_trait_id,
                        trait_args,
                        imp_mod,
                        block.span,
                        target_ty,
                        &mut subst,
                        is_default,
                    );
                    if !is_default && !block.where_trait_bounds.is_empty() {
                        self.bind_where_trait_bound_args(
                            &block.where_trait_bounds,
                            imp_mod,
                            Some(target_ty),
                            &mut subst,
                        );
                    }
                    if concrete_only {
                        return Some((idx, subst, fdecl, fattrs, fn_mod, fn_file));
                    }
                    let spec = (
                        is_exact_match,
                        self.trait_target_specificity(imp_gens, imp_target, imp_mod, 0),
                    );
                    if best_generic.as_ref().is_none_or(|(bs, _)| spec > *bs) {
                        best_generic = Some((spec, (idx, subst, fdecl, fattrs, fn_mod, fn_file)));
                    }
                }
            }
            if let Some((_, best)) = best_generic {
                return Some(best);
            }
        }
        // Pass 2: blanket trait impls (`impl<O: Bound> Trait for O { ... }`).
        for &idx in &blanket_idxs {
            let imp_ref = &self.trait_impls[idx];
            if let Some(rt) = required_trait
                && imp_ref.trait_id != Some(rt)
            {
                continue;
            }
            let imp_trait_id = imp_ref.trait_id;
            let imp_mod = imp_ref.mod_id;
            let block = Rc::clone(&imp_ref.block);
            let imp_gens = &block.generics;
            let imp_target = &block.target;
            let trait_args = block
                .trait_path
                .as_ref()
                .map_or(&[][..], |(_, a)| a.as_slice());
            let Some(pname) = blanket_target_param(imp_gens, imp_target) else {
                continue;
            };
            let mut subst = if !trait_arg_tys.is_empty() {
                let Some(s) = self.match_impl_target_with_trait_args(
                    imp_gens,
                    imp_target,
                    target_ty,
                    imp_trait_id,
                    trait_args,
                    trait_arg_tys,
                    imp_mod,
                ) else {
                    continue;
                };
                if !self.satisfies_subst_bounds_for_self(&s, imp_gens, imp_mod, Some(target_ty), 1)
                    || !self.satisfies_where_trait_bounds(
                        &s,
                        imp_gens,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(target_ty),
                        1,
                    )
                {
                    continue;
                }
                s
            } else {
                if !self.satisfies_param_bounds(
                    target_ty,
                    pname,
                    imp_gens,
                    None,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) {
                    continue;
                }
                let mut s = SubstEnv::default();
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                inf_types.insert(String::from(pname), target_ty);
                if let Some(fb) = imp_gens.iter().find_map(|g| match g {
                    GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } if name == pname => Some(fb),
                    _ => None,
                }) {
                    self.unify_fn_bound(
                        fb,
                        target_ty,
                        imp_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        Some(target_ty),
                    );
                }
                self.deduce_assoc_bounds(imp_gens, imp_mod, &mut inf_types, &mut inf_consts);
                for (k, v) in inf_types {
                    s.types.insert(k, v);
                }
                for (k, v) in inf_consts {
                    s.consts.insert(k, v);
                }
                let all_bound = imp_gens.iter().all(|gp| match gp {
                    GenericParam::Type { name, default, .. } => {
                        s.types.contains_key(name) || default.is_some()
                    }
                    GenericParam::Const { name, .. } => s.consts.contains_key(name),
                });
                if !all_bound
                    || !self.satisfies_subst_bounds_for_self(
                        &s,
                        imp_gens,
                        imp_mod,
                        Some(target_ty),
                        1,
                    )
                    || !self.satisfies_where_trait_bounds(
                        &s,
                        imp_gens,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(target_ty),
                        1,
                    )
                {
                    continue;
                }
                s
            };
            if let Some((fdecl, fattrs, fn_mod, fn_file)) =
                self.lookup_trait_impl_or_default_method(&self.trait_impls[idx], method)
                && (!require_self
                    || matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })))
            {
                let is_default =
                    self.trait_impl_uses_default_method(&self.trait_impls[idx], method);
                self.bind_trait_impl_header_type_args_ex(
                    imp_gens,
                    imp_trait_id,
                    trait_args,
                    imp_mod,
                    block.span,
                    target_ty,
                    &mut subst,
                    is_default,
                );
                if !is_default && !block.where_trait_bounds.is_empty() {
                    self.bind_where_trait_bound_args(
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(target_ty),
                        &mut subst,
                    );
                }
                return Some((idx, subst, fdecl, fattrs, fn_mod, fn_file));
            }
        }
        None
    }

    pub(crate) fn trait_impl_uses_default_method(
        &self,
        imp: &TraitImplTemplate,
        method: &str,
    ) -> bool {
        !imp.block
            .items
            .iter()
            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method))
    }

    pub(crate) fn trait_impl_uses_default_const(
        &self,
        imp: &TraitImplTemplate,
        const_name: &str,
    ) -> bool {
        !imp.block
            .items
            .iter()
            .any(|it| matches!(&it.kind, ItemKind::Const(c) if c.name == const_name))
    }

    pub(crate) fn bind_trait_impl_type_args(
        &mut self,
        imp: &TraitImplTemplate,
        target_ty: TypeId,
        subst: &mut SubstEnv,
    ) {
        let targs = imp
            .block
            .trait_path
            .as_ref()
            .map_or(&[][..], |(_, a)| a.as_slice());
        self.bind_trait_impl_header_type_args_ex(
            &imp.block.generics,
            imp.trait_id,
            targs,
            imp.mod_id,
            imp.block.span,
            target_ty,
            subst,
            false,
        );
        if !imp.block.where_trait_bounds.is_empty() {
            self.bind_where_trait_bound_args(
                &imp.block.where_trait_bounds,
                imp.mod_id,
                Some(target_ty),
                subst,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bind_trait_impl_header_type_args(
        &mut self,
        imp_generics: &[GenericParam],
        trait_id: Option<TraitId>,
        targs: &[GenericArg],
        imp_mod: usize,
        imp_span: Span,
        target_ty: TypeId,
        subst: &mut SubstEnv,
    ) {
        self.bind_trait_impl_header_type_args_ex(
            imp_generics,
            trait_id,
            targs,
            imp_mod,
            imp_span,
            target_ty,
            subst,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bind_trait_impl_header_type_args_ex(
        &mut self,
        imp_generics: &[GenericParam],
        trait_id: Option<TraitId>,
        targs: &[GenericArg],
        imp_mod: usize,
        imp_span: Span,
        target_ty: TypeId,
        subst: &mut SubstEnv,
        overwrite_trait_params: bool,
    ) {
        if overwrite_trait_params && subst.trait_header_bound {
            return;
        }
        if !imp_generics.is_empty() {
            self.bind_generic_trait_bound_args(imp_generics, imp_mod, Some(target_ty), subst);
        }
        let Some(tid) = trait_id else {
            return;
        };
        let (tgenerics, tmod) = {
            let tr = &self.traits[tid.0 as usize];
            (tr.decl.generics.clone(), tr.mod_id)
        };
        let mut extra_types = Vec::new();
        let mut extra_consts = Vec::new();
        let mut unresolved_trait_types = Vec::new();
        let mut unresolved_trait_consts = Vec::new();
        let mut resolved_targs = Vec::new();
        if !tgenerics.is_empty() {
            let saved_subst = core::mem::take(&mut self.subst_stack);
            self.push_subst(subst.clone());
            for (i, gp) in tgenerics.iter().enumerate() {
                match (gp, targs.get(i)) {
                    (GenericParam::Type { name, .. }, Some(GenericArg::Type(te))) => {
                        if let Ok(resolved) = self.resolve_type(te, imp_mod, Some(target_ty)) {
                            extra_types.push((name.clone(), resolved));
                            resolved_targs.push(resolved);
                            if let Some(top) = self.subst_stack.last_mut() {
                                top.types.insert(name.clone(), resolved);
                            }
                        } else if overwrite_trait_params {
                            unresolved_trait_types.push(name.clone());
                        }
                    }
                    (
                        GenericParam::Type {
                            name,
                            default: Some(dte),
                            ..
                        },
                        None,
                    ) => {
                        let resolved_def = self
                            .resolve_type(dte, tmod, Some(target_ty))
                            .ok()
                            .or_else(|| {
                                // Default like `I = <D as SolverDelegate>::Interner` when `D` is
                                // not yet bound in `subst`: check `imp_generics` assoc bounds
                                // (`D: SolverDelegate<Interner = I>`) where `I` is already bound.
                                if let TypeExprKind::Qualified {
                                    self_ty: qself,
                                    trait_path: qtp,
                                    assoc: qassoc,
                                    ..
                                } = &dte.kind
                                    && let TypeExprKind::Path {
                                        segs: qsegs,
                                        args: qargs,
                                    } = &qself.kind
                                    && qsegs.len() == 1
                                    && qargs.is_empty()
                                {
                                    let want_tlast = qtp.as_ref().and_then(|p| p.last());
                                    for igp in imp_generics {
                                        if let GenericParam::Type {
                                            name: iname,
                                            assoc_bounds,
                                            ..
                                        } = igp
                                            && *iname == qsegs[0]
                                        {
                                            for (atp, aname, ate) in assoc_bounds {
                                                if aname == qassoc
                                                    && want_tlast
                                                        .is_none_or(|w| atp.last() == Some(w))
                                                    && let Ok(rt) = self.resolve_type(
                                                        ate,
                                                        imp_mod,
                                                        Some(target_ty),
                                                    )
                                                {
                                                    return Some(rt);
                                                }
                                            }
                                        }
                                    }
                                }
                                None
                            });
                        if let Some(resolved) = resolved_def {
                            extra_types.push((name.clone(), resolved));
                            resolved_targs.push(resolved);
                            if let Some(top) = self.subst_stack.last_mut() {
                                top.types.insert(name.clone(), resolved);
                            }
                        } else if overwrite_trait_params {
                            unresolved_trait_types.push(name.clone());
                        }
                    }
                    (GenericParam::Const { name, ty, .. }, Some(arg)) => {
                        if let Ok(cty) = self.resolve_type(ty, tmod, Some(target_ty))
                            && let Ok(v) = self.eval_generic_const_arg(
                                arg,
                                cty,
                                imp_mod,
                                Some(target_ty),
                                imp_span,
                            )
                        {
                            extra_consts.push((name.clone(), (v, cty)));
                        } else if overwrite_trait_params {
                            unresolved_trait_consts.push(name.clone());
                        }
                    }
                    _ => {}
                }
            }
            self.pop_subst();
            self.subst_stack = saved_subst;
        }
        if overwrite_trait_params {
            let bound_any =
                tgenerics.is_empty() || !extra_types.is_empty() || !extra_consts.is_empty();
            for k in unresolved_trait_types {
                subst.types.remove(&k);
            }
            for k in unresolved_trait_consts {
                subst.consts.remove(&k);
            }
            for (k, v) in extra_types {
                subst.types.insert(k, v);
            }
            for (k, v) in extra_consts {
                subst.consts.insert(k, v);
            }
            if bound_any {
                subst.trait_header_bound = true;
            }
            if !tgenerics.is_empty() {
                self.bind_generic_trait_bound_args(&tgenerics, tmod, Some(target_ty), subst);
            }
        } else {
            for (k, v) in extra_types {
                subst.types.entry(k).or_insert(v);
            }
            for (k, v) in extra_consts {
                subst.consts.entry(k).or_insert(v);
            }
        }
        let expected_type_args = targs
            .iter()
            .filter(|ga| matches!(ga, GenericArg::Type(_)))
            .count();
        if resolved_targs.len() >= expected_type_args {
            let self_entry = subst
                .trait_bound_args
                .entry(String::from("Self"))
                .or_default();
            self_entry.retain(|(t, a)| *t != tid || a.len() >= resolved_targs.len());
            if !self_entry
                .iter()
                .any(|(t, a)| *t == tid && *a == resolved_targs)
            {
                self_entry.push((tid, resolved_targs));
            }
        }
    }

    /// Collect all supertraits of `tid` in deterministic DFS post-order, followed by `tid` itself.
    pub(crate) fn collect_supertraits(&self, tid: TraitId) -> Vec<TraitId> {
        let mut out = Vec::new();
        self.collect_supertraits_rec(tid, &mut out, 0);
        out
    }

    fn collect_supertraits_rec(&self, tid: TraitId, out: &mut Vec<TraitId>, depth: usize) {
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

    pub(crate) fn dyn_trait_has_fn_supertrait(&self, ty: TypeId) -> bool {
        let TypeKind::DynTrait(dt) = self.types.get(ty) else {
            return false;
        };
        if dt.fn_sig.is_some() {
            return true;
        }
        if dt.trait_id >= self.traits.len() {
            return false;
        }
        self.collect_supertraits(TraitId(dt.trait_id as u32))
            .iter()
            .any(|&tid| {
                self.traits[tid.0 as usize]
                    .decl
                    .supertrait_fn_bound
                    .is_some()
            })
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
                .any(|g| matches!(g, GenericParam::Type { .. } | GenericParam::Const { .. }))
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
                if let GenericParam::Type { name, .. } = gp
                    && let Some(&tid) = dt.type_args.get(ti)
                {
                    subst.types.insert(name.clone(), tid);
                    ti += 1;
                }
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

    fn get_or_create_vtable_inner(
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
                if cinfo.params != *fparams || cinfo.ret != fret {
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
                        if cinfo.params != fparams || cinfo.ret != fret {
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
                        GenericParam::Type { name, .. } => {
                            if let Some(&tid) = impl_subst.types.get(name) {
                                mono_args.push(MonoArg::Type(tid));
                            }
                        }
                        GenericParam::Const { name, .. } => {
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

    fn get_or_create_byval_closure_vtable_shim(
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
        self.fn_sigs.push(super::FnSig {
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

    fn get_or_create_fnptr_vtable_shim(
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
        self.fn_sigs.push(super::FnSig {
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
            kind: HirExprKind::CallIndirect {
                callee: Box::new(deref_fn),
                args: call_args,
            },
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
    fn get_or_create_box_dyn_fn_vtable_shim(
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
        self.fn_sigs.push(super::FnSig {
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
            kind: HirExprKind::DynMethodCall {
                receiver: Box::new(dyn_recv),
                slot: 0,
                args: call_args,
                self_param_ty: TY_USIZE,
                param_tys: fparams.to_vec(),
                ret_ty: fret,
            },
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

    pub(crate) fn trait_impl_has_method(&self, imp: &TraitImplTemplate, method: &str) -> bool {
        if imp
            .block
            .items
            .iter()
            .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == method && f.body.is_some()))
        {
            return true;
        }
        if let Some(tid) = imp.trait_id {
            let tr = &self.traits[tid.0 as usize];
            if tr
                .decl
                .items
                .iter()
                .any(|it| matches!(it, TraitItem::Fn(f) if f.name == method && f.body.is_some()))
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn lookup_trait_impl_or_default_method(
        &self,
        imp: &TraitImplTemplate,
        method: &str,
    ) -> Option<(FnDecl, Vec<Attr>, usize, FileId)> {
        if let Some((f, a)) = imp.block.items.iter().find_map(|it| match &it.kind {
            ItemKind::Fn(f) if f.name == method && f.body.is_some() => {
                Some((f.clone(), it.attrs.clone()))
            }
            _ => None,
        }) {
            return Some((f, a, imp.mod_id, imp.file));
        }
        if let Some(tid) = imp.trait_id {
            let tr = &self.traits[tid.0 as usize];
            if let Some(f) = tr.decl.items.iter().find_map(|it| match it {
                TraitItem::Fn(f) if f.name == method && f.body.is_some() => Some(f.clone()),
                _ => None,
            }) {
                return Some((f, Vec::new(), tr.mod_id, tr.file));
            }
        }
        None
    }

    /// Resolve an associated type (`<concrete_ty as Trait>::assoc` or `concrete_ty::assoc`)
    /// from matching trait impls (specific/generic first, then blanket) or trait defaults.
    pub(crate) fn resolve_assoc_type(
        &mut self,
        concrete_ty: TypeId,
        required_trait: Option<TraitId>,
        assoc_name: &str,
    ) -> Option<TypeId> {
        self.resolve_assoc_type_with_args(
            concrete_ty,
            required_trait,
            &[],
            assoc_name,
            &[],
            0,
            None,
            Span::DUMMY,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_assoc_type_with_args(
        &mut self,
        concrete_ty: TypeId,
        required_trait: Option<TraitId>,
        trait_arg_tys: &[TypeId],
        assoc_name: &str,
        gat_args: &[GenericArg],
        call_mod: usize,
        call_self_ty: Option<TypeId>,
        span: Span,
    ) -> Option<TypeId> {
        if self.assoc_type_active.len() >= 96 {
            return None;
        }
        let top_level = self.assoc_type_active.is_empty() && self.deduce_assoc_depth == 0;
        if gat_args.is_empty() {
            if self.assoc_type_cache.0 != self.trait_impls.len() {
                self.assoc_type_cache.1.clear();
                self.assoc_type_cache.0 = self.trait_impls.len();
            }
            if let Some(&cached) = self.assoc_type_cache.1.get(&AssocTypeKeyRef(
                concrete_ty,
                required_trait,
                trait_arg_tys,
                assoc_name,
            )) && (top_level || cached.is_some())
            {
                return cached;
            }
            let res = self.resolve_assoc_type_with_args_uncached(
                concrete_ty,
                required_trait,
                trait_arg_tys,
                assoc_name,
                gat_args,
                call_mod,
                call_self_ty,
                span,
            );
            if self.assoc_type_cache.0 == self.trait_impls.len() && (top_level || res.is_some()) {
                self.assoc_type_cache.1.insert(
                    (
                        concrete_ty,
                        required_trait,
                        trait_arg_tys.to_vec(),
                        String::from(assoc_name),
                    ),
                    res,
                );
            }
            return res;
        }
        self.resolve_assoc_type_with_args_uncached(
            concrete_ty,
            required_trait,
            trait_arg_tys,
            assoc_name,
            gat_args,
            call_mod,
            call_self_ty,
            span,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_assoc_type_with_args_uncached(
        &mut self,
        concrete_ty: TypeId,
        required_trait: Option<TraitId>,
        trait_arg_tys: &[TypeId],
        assoc_name: &str,
        gat_args: &[GenericArg],
        call_mod: usize,
        call_self_ty: Option<TypeId>,
        span: Span,
    ) -> Option<TypeId> {
        if self.assoc_type_active.len() >= 96 {
            return None;
        }
        if let TypeKind::DynTrait(dt) = self.types.get(concrete_ty).clone() {
            if let Some(&(_, aty)) = dt.assoc_bindings.iter().find(|(n, _)| n == assoc_name) {
                return Some(aty);
            }
            let mut visited = alloc::collections::BTreeSet::new();
            let mut queue = alloc::vec![dt.trait_id];
            while let Some(tid) = queue.pop() {
                if !visited.insert(tid) || tid >= self.traits.len() {
                    continue;
                }
                let tmod = self.traits[tid].mod_id;
                let assocs = self.traits[tid].decl.supertrait_assocs.clone();
                if let Some((_, ate)) = assocs.iter().find(|(n, _)| n == assoc_name) {
                    let subst = self.dyn_trait_subst(&dt);
                    self.push_subst(subst);
                    let res = self.resolve_type(ate, tmod, Some(concrete_ty)).ok();
                    self.pop_subst();
                    if let Some(aty) = res {
                        return Some(aty);
                    }
                }
                let supers = self.traits[tid].decl.supertraits.clone();
                for sb in &supers {
                    if let Some(stid) = self.resolve_trait_path(sb, tmod) {
                        queue.push(stid.0 as usize);
                    }
                }
            }
        }
        if assoc_name == "Output"
            && let Some(ainfo) = self.async_futures.get(&concrete_ty)
            && required_trait.is_none_or(|rt| Some(rt) == self.core_future_trait_id())
        {
            return Some(ainfo.output_ty);
        }
        if assoc_name == "Output"
            && required_trait.is_none_or(|rt| {
                matches!(
                    self.traits[rt.0 as usize].decl.name.as_str(),
                    "FnOnce" | "FnMut" | "Fn"
                )
            })
        {
            let fn_inner = self.peel_fn_wrappers(concrete_ty);
            let fn_ret = if let Some(ci) = self
                .closures
                .get(&concrete_ty)
                .or_else(|| self.closures.get(&fn_inner))
            {
                Some(ci.ret)
            } else if let TypeKind::FnPtr(fp) = self.types.get(concrete_ty) {
                Some(fp.ret)
            } else if let TypeKind::FnPtr(fp) = self.types.get(fn_inner) {
                Some(fp.ret)
            } else if let TypeKind::DynTrait(dt) = self.types.get(concrete_ty)
                && let Some((_, r)) = &dt.fn_sig
            {
                Some(*r)
            } else if let TypeKind::DynTrait(dt) = self.types.get(fn_inner)
                && let Some((_, r)) = &dt.fn_sig
            {
                Some(*r)
            } else {
                None
            };
            if let Some(ret_ty) = fn_ret {
                return Some(ret_ty);
            }
        }
        let bind_gat = |this: &mut Sema,
                        gat_params: &[GenericParam],
                        eval_mod: usize,
                        subst: &mut SubstEnv| {
            for (gp, ga) in gat_params.iter().zip(gat_args.iter()) {
                match (gp, ga) {
                    (GenericParam::Type { name, .. }, GenericArg::Type(te)) => {
                        if let Ok(t) = this.resolve_type(te, call_mod, call_self_ty) {
                            subst.types.insert(name.clone(), t);
                        }
                    }
                    (GenericParam::Const { name, ty, .. }, arg) => {
                        if let Ok(cty) = this.resolve_type(ty, eval_mod, Some(concrete_ty))
                            && let Ok(v) =
                                this.eval_generic_const_arg(arg, cty, call_mod, call_self_ty, span)
                        {
                            subst.consts.insert(name.clone(), (v, cty));
                        }
                    }
                    _ => {}
                }
            }
        };
        self.sync_trait_impl_index();
        let mut pass1_idxs = Vec::new();
        if let Some(v) = self.trait_impl_assoc_by_head.get(&NameHeadRef(
            assoc_name,
            ImplTargetHead::Concrete(concrete_ty),
        )) {
            pass1_idxs.extend_from_slice(v);
        }
        if let Some(sh) = self.secondary_head_for_ty(concrete_ty)
            && let Some(v) = self
                .trait_impl_assoc_by_head
                .get(&NameHeadRef(assoc_name, sh))
        {
            pass1_idxs.extend_from_slice(v);
        }
        if let Some(v) = self
            .trait_impl_assoc_by_head
            .get(&NameHeadRef(assoc_name, ImplTargetHead::Unresolved))
        {
            pass1_idxs.extend_from_slice(v);
        }
        let pass2_idxs = self
            .trait_impl_assoc_type_index
            .get(assoc_name)
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        if pass1_idxs.is_empty() && pass2_idxs.is_empty() {
            return None;
        }
        // Pass 1: specific / generic non-blanket trait impls (preferring concrete,
        // then highest AST target specificity so `&mut [MaybeUninit<T>]` beats `&mut [T]`).
        let mut best_assoc: Option<(usize, TypeId)> = None;
        for &idx in &pass1_idxs {
            if self
                .assoc_type_active
                .iter()
                .any(|(t, i, a)| *t == concrete_ty && *i == idx && a == assoc_name)
            {
                continue;
            }
            let imp_ref = &self.trait_impls[idx];
            if let Some(rt) = required_trait
                && imp_ref.trait_id != Some(rt)
            {
                continue;
            }
            if let Some(rt) = imp_ref.resolved_target
                && rt != concrete_ty
            {
                continue;
            }
            let imp_resolved = imp_ref.resolved_target;
            let imp_trait_id = imp_ref.trait_id;
            let imp_mod = imp_ref.mod_id;
            let block = Rc::clone(&imp_ref.block);
            let imp_span = block.span;
            let imp_gens = &block.generics;
            let imp_target = &block.target;
            let imp_targs = block
                .trait_path
                .as_ref()
                .map_or(&[][..], |(_, a)| a.as_slice());
            let matched = if let Some(rt) = imp_resolved {
                if rt == concrete_ty {
                    let mut args_ok = true;
                    if !trait_arg_tys.is_empty() {
                        for (i, &aty) in trait_arg_tys.iter().enumerate() {
                            if let Some(ga) = imp_targs.get(i) {
                                if let GenericArg::Type(ate) = ga
                                    && self.resolve_type(ate, imp_mod, Some(concrete_ty)).ok()
                                        != Some(aty)
                                {
                                    args_ok = false;
                                    break;
                                }
                            } else if let Some(tid) = imp_trait_id
                                && let Some(GenericParam::Type {
                                    default: Some(def_te),
                                    ..
                                }) = self.traits[tid.0 as usize].decl.generics.get(i).cloned()
                            {
                                let tmod = self.traits[tid.0 as usize].mod_id;
                                if self.resolve_type(&def_te, tmod, Some(concrete_ty)).ok()
                                    != Some(aty)
                                {
                                    args_ok = false;
                                    break;
                                }
                            } else {
                                args_ok = false;
                                break;
                            }
                        }
                    }
                    args_ok.then(SubstEnv::default)
                } else {
                    None
                }
            } else if imp_gens.is_empty() {
                let saved = core::mem::take(&mut self.subst_stack);
                let resolved = self.resolve_type(imp_target, imp_mod, None).ok();
                self.subst_stack = saved;
                if let Some(rt) = resolved {
                    self.trait_impls[idx].resolved_target = Some(rt);
                    if rt == concrete_ty {
                        self.match_impl_target_with_trait_args(
                            imp_gens,
                            imp_target,
                            concrete_ty,
                            imp_trait_id,
                            imp_targs,
                            trait_arg_tys,
                            imp_mod,
                        )
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                self.assoc_type_active
                    .push((concrete_ty, idx, String::from(assoc_name)));
                let m = self.match_impl_target_with_trait_args_where(
                    imp_gens,
                    imp_target,
                    concrete_ty,
                    imp_trait_id,
                    imp_targs,
                    trait_arg_tys,
                    &block.where_assoc_bounds,
                    &block.where_trait_bounds,
                    imp_mod,
                    false,
                );
                self.assoc_type_active.pop();
                m
            };
            if let Some(mut subst) = matched {
                let Some((te, gat_params, eval_mod)) =
                    self.lookup_trait_impl_or_default_type(&self.trait_impls[idx], assoc_name)
                else {
                    continue;
                };
                if !gat_args.is_empty() && gat_params.len() < gat_args.len() {
                    continue;
                }
                self.assoc_type_active
                    .push((concrete_ty, idx, String::from(assoc_name)));
                self.bind_trait_impl_header_type_args(
                    imp_gens,
                    imp_trait_id,
                    imp_targs,
                    imp_mod,
                    imp_span,
                    concrete_ty,
                    &mut subst,
                );
                if !block.where_trait_bounds.is_empty() {
                    self.bind_where_trait_bound_args(
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        &mut subst,
                    );
                }
                for gp in imp_gens {
                    if let GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } = gp
                        && let Some(&fty) = subst.types.get(name)
                    {
                        let mut inf_t = subst.types.clone();
                        let mut inf_c = subst.consts.clone();
                        self.unify_fn_bound(
                            fb,
                            fty,
                            imp_gens,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            Some(concrete_ty),
                        );
                        subst.types = inf_t;
                        subst.consts = inf_c;
                    }
                }
                // Unify associated type bounds on bound generic params (e.g.
                // `impl<Fut, F, T> Future for Map<Fut, F> where F: FnOnce1<Fut::Output, Output = T>`).
                if !imp_gens.iter().all(|gp| match gp {
                    GenericParam::Type { name, default, .. } => {
                        subst.types.contains_key(name) || default.is_some()
                    }
                    GenericParam::Const { name, .. } => subst.consts.contains_key(name),
                }) {
                    self.deduce_assoc_bounds_with_self(
                        imp_gens,
                        imp_mod,
                        Some(concrete_ty),
                        &mut subst.types,
                        &mut subst.consts,
                    );
                }
                if !gat_args.is_empty() {
                    bind_gat(self, &gat_params, eval_mod, &mut subst);
                }
                self.push_subst(subst);
                let prev_tait = self.allow_tait;
                self.allow_tait = true;
                let res = self.resolve_type(&te, eval_mod, Some(concrete_ty));
                self.allow_tait = prev_tait;
                self.pop_subst();
                self.assoc_type_active.pop();
                if let Ok(tid) = res {
                    if imp_resolved.is_some() {
                        return Some(tid);
                    }
                    let spec = self.trait_target_specificity(imp_gens, imp_target, imp_mod, 0);
                    if best_assoc.is_none_or(|(bs, _)| spec > bs) {
                        best_assoc = Some((spec, tid));
                    }
                }
            }
        }
        if let Some((_, tid)) = best_assoc {
            return Some(tid);
        }
        // Pass 2: blanket trait impls.
        for &idx in &pass2_idxs {
            if self
                .assoc_type_active
                .iter()
                .any(|(t, i, a)| *t == concrete_ty && *i == idx && a == assoc_name)
            {
                continue;
            }
            let imp_ref = &self.trait_impls[idx];
            if let Some(rt) = required_trait
                && imp_ref.trait_id != Some(rt)
            {
                continue;
            }
            let imp_trait_id = imp_ref.trait_id;
            let imp_mod = imp_ref.mod_id;
            let block = Rc::clone(&imp_ref.block);
            let imp_span = block.span;
            let imp_gens = &block.generics;
            let imp_target = &block.target;
            let imp_targs = block
                .trait_path
                .as_ref()
                .map_or(&[][..], |(_, a)| a.as_slice());
            let Some(pname) = blanket_target_param(imp_gens, imp_target) else {
                continue;
            };
            self.assoc_type_active
                .push((concrete_ty, idx, String::from(assoc_name)));
            let sat_ok = self.satisfies_param_bounds(
                concrete_ty,
                pname,
                imp_gens,
                None,
                imp_mod,
                Some(concrete_ty),
                3,
            );
            self.assoc_type_active.pop();
            if sat_ok {
                let mut subst = if !trait_arg_tys.is_empty() {
                    self.assoc_type_active
                        .push((concrete_ty, idx, String::from(assoc_name)));
                    let matched_s = self.match_impl_target_with_trait_args(
                        imp_gens,
                        imp_target,
                        concrete_ty,
                        imp_trait_id,
                        imp_targs,
                        trait_arg_tys,
                        imp_mod,
                    );
                    self.assoc_type_active.pop();
                    let Some(s) = matched_s else {
                        continue;
                    };
                    if !self.satisfies_subst_bounds_for_self(
                        &s,
                        imp_gens,
                        imp_mod,
                        Some(concrete_ty),
                        1,
                    ) {
                        continue;
                    }
                    s
                } else {
                    let mut s = SubstEnv::default();
                    s.types.insert(String::from(pname), concrete_ty);
                    if let Some(fb) = imp_gens.iter().find_map(|g| match g {
                        GenericParam::Type {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } if name == pname => Some(fb),
                        _ => None,
                    }) {
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        inf_types.insert(String::from(pname), concrete_ty);
                        self.unify_fn_bound(
                            fb,
                            concrete_ty,
                            imp_gens,
                            &mut inf_types,
                            &mut inf_consts,
                            imp_mod,
                            Some(concrete_ty),
                        );
                        for (k, v) in inf_types {
                            s.types.insert(k, v);
                        }
                        for (k, v) in inf_consts {
                            s.consts.insert(k, v);
                        }
                    }
                    // Unify associated type bounds on the blanket target param (e.g.
                    // `impl<F, T, E> TryFuture for F where F: Future<Output = Result<T, E>>`).
                    if !imp_gens.iter().all(|gp| match gp {
                        GenericParam::Type { name, default, .. } => {
                            s.types.contains_key(name) || default.is_some()
                        }
                        GenericParam::Const { name, .. } => s.consts.contains_key(name),
                    }) && imp_gens.iter().any(|g| {
                        matches!(
                            g,
                            GenericParam::Type {
                                name, assoc_bounds, ..
                            } if name == pname && !assoc_bounds.is_empty()
                        )
                    }) {
                        self.assoc_type_active
                            .push((concrete_ty, idx, String::from(assoc_name)));
                        self.deduce_assoc_bounds_with_self(
                            imp_gens,
                            imp_mod,
                            Some(concrete_ty),
                            &mut s.types,
                            &mut s.consts,
                        );
                        self.assoc_type_active.pop();
                    }
                    let all_bound = imp_gens.iter().all(|gp| match gp {
                        GenericParam::Type { name, default, .. } => {
                            s.types.contains_key(name) || default.is_some()
                        }
                        GenericParam::Const { name, .. } => s.consts.contains_key(name),
                    });
                    if !all_bound {
                        continue;
                    }
                    s
                };
                let Some((te, gat_params, eval_mod)) =
                    self.lookup_trait_impl_or_default_type(&self.trait_impls[idx], assoc_name)
                else {
                    continue;
                };
                if !gat_args.is_empty() && gat_params.len() < gat_args.len() {
                    continue;
                }
                self.assoc_type_active
                    .push((concrete_ty, idx, String::from(assoc_name)));
                self.bind_trait_impl_header_type_args(
                    imp_gens,
                    imp_trait_id,
                    imp_targs,
                    imp_mod,
                    imp_span,
                    concrete_ty,
                    &mut subst,
                );
                if !block.where_trait_bounds.is_empty() {
                    self.bind_where_trait_bound_args(
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        &mut subst,
                    );
                }
                for gp in imp_gens {
                    if let GenericParam::Type {
                        name,
                        fn_bound: Some(fb),
                        ..
                    } = gp
                        && let Some(&fty) = subst.types.get(name)
                    {
                        let mut inf_t = subst.types.clone();
                        let mut inf_c = subst.consts.clone();
                        self.unify_fn_bound(
                            fb,
                            fty,
                            imp_gens,
                            &mut inf_t,
                            &mut inf_c,
                            imp_mod,
                            Some(concrete_ty),
                        );
                        subst.types = inf_t;
                        subst.consts = inf_c;
                    }
                }
                // Unify associated type bounds on bound generic params (e.g.
                // `impl<Fut, F, T> Future for Map<Fut, F> where F: FnOnce1<Fut::Output, Output = T>`).
                if !imp_gens.iter().all(|gp| match gp {
                    GenericParam::Type { name, default, .. } => {
                        subst.types.contains_key(name) || default.is_some()
                    }
                    GenericParam::Const { name, .. } => subst.consts.contains_key(name),
                }) {
                    self.deduce_assoc_bounds_with_self(
                        imp_gens,
                        imp_mod,
                        Some(concrete_ty),
                        &mut subst.types,
                        &mut subst.consts,
                    );
                }
                if !gat_args.is_empty() {
                    bind_gat(self, &gat_params, eval_mod, &mut subst);
                }
                self.push_subst(subst);
                let prev_tait = self.allow_tait;
                self.allow_tait = true;
                let res = self.resolve_type(&te, eval_mod, Some(concrete_ty));
                self.allow_tait = prev_tait;
                self.pop_subst();
                self.assoc_type_active.pop();
                if let Ok(tid) = res {
                    return Some(tid);
                }
            }
        }
        if let Some(rt) = required_trait {
            let guard = (
                concrete_ty,
                usize::MAX - rt.0 as usize,
                String::from(assoc_name),
            );
            if !self.assoc_type_active.contains(&guard) {
                let supers = self.collect_supertraits(rt);
                self.assoc_type_active.push(guard);
                let mut found = None;
                for stid in supers {
                    if stid == rt || (stid.0 as usize) >= self.traits.len() {
                        continue;
                    }
                    let declares_assoc =
                        self.traits[stid.0 as usize].decl.items.iter().any(
                            |it| matches!(it, TraitItem::Type { name, .. } if name == assoc_name),
                        );
                    if !declares_assoc {
                        continue;
                    }
                    if let Some(tid) = self.resolve_assoc_type_with_args(
                        concrete_ty,
                        Some(stid),
                        &[],
                        assoc_name,
                        gat_args,
                        call_mod,
                        call_self_ty,
                        span,
                    ) {
                        found = Some(tid);
                        break;
                    }
                }
                self.assoc_type_active.pop();
                if let Some(tid) = found {
                    return Some(tid);
                }
            }
        }
        if assoc_name == "Output" {
            let fn_inner = self.peel_fn_wrappers(concrete_ty);
            if let Some(cinfo) = self
                .closures
                .get(&concrete_ty)
                .or_else(|| self.closures.get(&fn_inner))
            {
                return Some(cinfo.ret);
            }
            if let TypeKind::FnPtr(fp) = self.types.get(fn_inner) {
                return Some(fp.ret);
            }
            if let TypeKind::DynTrait(dt) = self.types.get(fn_inner)
                && let Some((_, ret)) = dt.fn_sig
            {
                return Some(ret);
            }
            if self.types.is_int(concrete_ty)
                || self.types.is_float(concrete_ty)
                || concrete_ty == TY_BOOL
            {
                return Some(concrete_ty);
            }
        }
        if assoc_name == "Target"
            && let Some(inner) = self.types.deref_inner(concrete_ty)
        {
            return Some(inner);
        }
        None
    }

    pub(crate) fn lookup_trait_impl_or_default_type(
        &self,
        imp: &TraitImplTemplate,
        assoc_name: &str,
    ) -> Option<(TypeExpr, Vec<GenericParam>, usize)> {
        if let Some((te, gens)) = imp.block.items.iter().find_map(|it| match &it.kind {
            ItemKind::TypeAlias {
                name, generics, ty, ..
            } if name == assoc_name => Some((ty.clone(), generics.clone())),
            _ => None,
        }) {
            return Some((te, gens, imp.mod_id));
        }
        if let Some(tid) = imp.trait_id {
            let tr = &self.traits[tid.0 as usize];
            if let Some((te, gens)) = tr.decl.items.iter().find_map(|it| match it {
                TraitItem::Type {
                    name,
                    generics,
                    default: Some(dty),
                    ..
                } if name == assoc_name => Some((dty.clone(), generics.clone())),
                _ => None,
            }) {
                return Some((te, gens, tr.mod_id));
            }
        }
        None
    }

    /// Resolve an associated constant, preferring traits in scope in `mod_id`
    /// (then traits from the same crate) before global trait impl fallback.
    pub(crate) fn resolve_trait_assoc_const_in_mod(
        &mut self,
        concrete_ty: TypeId,
        const_name: &str,
        expected: Option<TypeId>,
        mod_id: usize,
    ) -> Option<(ConstVal, TypeId)> {
        if let Some(cv) =
            crate::rust::sema::resolve::builtin_type_const(&self.types, concrete_ty, const_name)
        {
            return Some(cv);
        }
        if let Some(cv) = self.get_inherent_const(concrete_ty, const_name).cloned() {
            return Some(cv);
        }
        if let Some(cv) = self.resolve_generic_impl_const(concrete_ty, const_name) {
            return Some(cv);
        }
        self.sync_traits_method_index();
        if let Some(all_const_tids) = self.traits_by_const_name.get(const_name).cloned() {
            let mut local_tids: Vec<TraitId> = Vec::new();
            for &tid in self.modules[mod_id].traits.values() {
                if !local_tids.contains(&tid) && all_const_tids.contains(&tid) {
                    local_tids.push(tid);
                }
            }
            local_tids.sort_unstable();
            for tid in local_tids {
                if let Some(cv) =
                    self.resolve_trait_assoc_const(concrete_ty, Some(tid), const_name, expected)
                {
                    return Some(cv);
                }
            }
            let cur_root = self.modules[mod_id].crate_root;
            let same_crate_tids: Vec<TraitId> = all_const_tids
                .into_iter()
                .filter(|tid| {
                    self.modules[self.traits[tid.0 as usize].mod_id].crate_root == cur_root
                })
                .collect();
            for tid in same_crate_tids {
                if let Some(cv) =
                    self.resolve_trait_assoc_const(concrete_ty, Some(tid), const_name, expected)
                {
                    return Some(cv);
                }
            }
        }
        self.resolve_trait_assoc_const(concrete_ty, None, const_name, expected)
    }

    /// Resolve an associated constant (`<concrete_ty as Trait>::CONST`, `Self::CONST`, or
    /// `concrete_ty::CONST`) from inherent consts, generic impl consts, or trait impls.
    pub(crate) fn resolve_trait_assoc_const(
        &mut self,
        concrete_ty: TypeId,
        required_trait: Option<TraitId>,
        const_name: &str,
        expected: Option<TypeId>,
    ) -> Option<(ConstVal, TypeId)> {
        self.resolve_trait_assoc_const_with_args(
            concrete_ty,
            required_trait,
            &[],
            const_name,
            expected,
        )
    }

    pub(crate) fn resolve_trait_assoc_const_with_args(
        &mut self,
        concrete_ty: TypeId,
        required_trait: Option<TraitId>,
        trait_args: &[TypeId],
        const_name: &str,
        expected: Option<TypeId>,
    ) -> Option<(ConstVal, TypeId)> {
        if required_trait.is_none() && trait_args.is_empty() {
            if let Some(cv) =
                crate::rust::sema::resolve::builtin_type_const(&self.types, concrete_ty, const_name)
            {
                return Some(cv);
            }
            if let Some(cv) = self.get_inherent_const(concrete_ty, const_name).cloned() {
                return Some(cv);
            }
            if let Some(cv) = self.resolve_generic_impl_const(concrete_ty, const_name) {
                return Some(cv);
            }
        }
        self.sync_trait_impl_index();
        let mut non_blanket_idxs = Vec::new();
        if let Some(v) = self.trait_impl_const_by_head.get(&NameHeadRef(
            const_name,
            ImplTargetHead::Concrete(concrete_ty),
        )) {
            non_blanket_idxs.extend_from_slice(v);
        }
        if let Some(sh) = self.secondary_head_for_ty(concrete_ty)
            && let Some(v) = self
                .trait_impl_const_by_head
                .get(&NameHeadRef(const_name, sh))
        {
            non_blanket_idxs.extend_from_slice(v);
        }
        if let Some(v) = self
            .trait_impl_const_by_head
            .get(&NameHeadRef(const_name, ImplTargetHead::Unresolved))
        {
            non_blanket_idxs.extend_from_slice(v);
        }
        let blanket_idxs = self
            .trait_impl_const_index
            .get(const_name)
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        if non_blanket_idxs.is_empty() && blanket_idxs.is_empty() {
            return None;
        }
        let mut first_match: Option<(ConstVal, TypeId)> = None;
        for (is_blanket_pass, idxs) in [(false, &non_blanket_idxs), (true, &blanket_idxs)] {
            for &idx in idxs {
                let imp_ref = &self.trait_impls[idx];
                if let Some(rt) = required_trait
                    && imp_ref.trait_id != Some(rt)
                {
                    continue;
                }
                if let Some(rt) = imp_ref.resolved_target
                    && rt != concrete_ty
                {
                    continue;
                }
                let imp_resolved = imp_ref.resolved_target;
                let imp_mod = imp_ref.mod_id;
                let imp_tid = imp_ref.trait_id;
                let block = Rc::clone(&imp_ref.block);
                let imp_targs = block
                    .trait_path
                    .as_ref()
                    .map_or_else(Vec::new, |(_, a)| a.clone());
                let mut subst = if let Some(rt) = imp_resolved
                    && trait_args.is_empty()
                {
                    if rt != concrete_ty {
                        continue;
                    }
                    SubstEnv::default()
                } else if is_blanket_pass && trait_args.is_empty() {
                    let Some(pname) = blanket_target_param(&block.generics, &block.target) else {
                        continue;
                    };
                    if !self.satisfies_param_bounds(
                        concrete_ty,
                        pname,
                        &block.generics,
                        None,
                        imp_mod,
                        Some(concrete_ty),
                        1,
                    ) {
                        continue;
                    }
                    let mut s = SubstEnv::default();
                    s.types.insert(String::from(pname), concrete_ty);
                    s
                } else {
                    let Some(s) = self.match_impl_target_with_trait_args(
                        &block.generics,
                        &block.target,
                        concrete_ty,
                        imp_tid,
                        &imp_targs,
                        trait_args,
                        imp_mod,
                    ) else {
                        continue;
                    };
                    if !self.satisfies_subst_bounds_for_self(
                        &s,
                        &block.generics,
                        imp_mod,
                        Some(concrete_ty),
                        1,
                    ) {
                        continue;
                    }
                    s
                };
                let Some((cty_expr, init_expr, eval_mod)) =
                    self.lookup_trait_impl_or_default_const(&self.trait_impls[idx], const_name)
                else {
                    continue;
                };
                self.bind_generic_trait_bound_args(
                    &block.generics,
                    imp_mod,
                    Some(concrete_ty),
                    &mut subst,
                );
                if !block.where_trait_bounds.is_empty() {
                    self.bind_where_trait_bound_args(
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        &mut subst,
                    );
                    self.push_subst(subst.clone());
                    let mut extra_ty_bounds: Vec<(TypeId, TraitId, Vec<TypeId>)> = Vec::new();
                    for (lhs_te, tpath, targs) in &block.where_trait_bounds {
                        if let Ok(lhs_ty) = self.resolve_type(lhs_te, imp_mod, Some(concrete_ty))
                            && let Some(btid) = self.resolve_trait_path(tpath, imp_mod)
                        {
                            let mut resolved = Vec::new();
                            let mut ok = true;
                            for ga in targs {
                                if let GenericArg::Type(te) = ga {
                                    if let Ok(rt) =
                                        self.resolve_type(te, imp_mod, Some(concrete_ty))
                                    {
                                        resolved.push(rt);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                            if ok {
                                extra_ty_bounds.push((lhs_ty, btid, resolved));
                            }
                        }
                    }
                    self.pop_subst();
                    for (lhs_ty, btid, resolved) in extra_ty_bounds {
                        let entry = subst.ty_trait_bound_args.entry(lhs_ty).or_default();
                        let pair = (btid, resolved);
                        if !entry.contains(&pair) {
                            entry.push(pair);
                        }
                    }
                }
                let is_default_const =
                    self.trait_impl_uses_default_const(&self.trait_impls[idx], const_name);
                self.bind_trait_impl_header_type_args_ex(
                    &block.generics,
                    imp_tid,
                    &imp_targs,
                    imp_mod,
                    block.span,
                    concrete_ty,
                    &mut subst,
                    is_default_const,
                );
                let cache_key = (
                    concrete_ty,
                    idx,
                    String::from(const_name),
                    trait_args.to_vec(),
                );
                if let Some(cached) = self.assoc_const_cache.get(&cache_key).cloned() {
                    if expected.is_none_or(|e| cached.1 == e) {
                        return Some(cached);
                    }
                    first_match.get_or_insert(cached);
                    continue;
                }
                if self.assoc_const_active.contains(&cache_key)
                    || self.assoc_const_active.len() >= 16
                {
                    continue;
                }
                self.assoc_const_active.push(cache_key.clone());
                let prev_touched = self.const_eval_touched_async;
                self.const_eval_touched_async = false;
                self.push_subst(subst.clone());
                let eval_res = (|| -> Option<(ConstVal, TypeId)> {
                    let cty = self
                        .resolve_type(&cty_expr, eval_mod, Some(concrete_ty))
                        .ok()?;
                    let (cv, _) = self
                        .eval_const_expr(&init_expr, Some(cty), eval_mod, Some(concrete_ty))
                        .ok()?;
                    Some((cv, cty))
                })();
                self.pop_subst();
                let touched = self.const_eval_touched_async;
                self.const_eval_touched_async = prev_touched || touched;
                self.assoc_const_active.pop();
                if let Some((cv, cty)) = eval_res {
                    let val = if touched && !self.async_layouts_finalized {
                        if self.const_eval_depth == 0 {
                            let gid = self.register_deferred_async_const(
                                Some((concrete_ty, format!("trait#{idx}::{const_name}"))),
                                &cv,
                                cty,
                                init_expr.clone(),
                                eval_mod,
                                Some(concrete_ty),
                                Some(subst),
                                block.span,
                            );
                            (ConstVal::DeferredGlobal(gid), cty)
                        } else {
                            (cv, cty)
                        }
                    } else {
                        let pair = (cv, cty);
                        self.assoc_const_cache.insert(cache_key, pair.clone());
                        pair
                    };
                    if expected.is_none_or(|e| val.1 == e) {
                        return Some(val);
                    }
                    first_match.get_or_insert(val);
                }
            }
        }
        first_match
    }

    fn lookup_trait_impl_or_default_const(
        &self,
        imp: &TraitImplTemplate,
        const_name: &str,
    ) -> Option<(TypeExpr, Expr, usize)> {
        if let Some((ty, init)) = imp.block.items.iter().find_map(|it| match &it.kind {
            ItemKind::Const(c) if c.name == const_name => Some((c.ty.clone(), c.init.clone())),
            _ => None,
        }) {
            return Some((ty, init, imp.mod_id));
        }
        if let Some(tid) = imp.trait_id {
            let tr = &self.traits[tid.0 as usize];
            if let Some((ty, init)) = tr.decl.items.iter().find_map(|it| match it {
                TraitItem::Const {
                    name,
                    ty,
                    default: Some(init),
                    ..
                } if name == const_name => Some((ty.clone(), init.clone())),
                _ => None,
            }) {
                return Some((ty, init, tr.mod_id));
            }
        }
        None
    }
    fn trait_target_specificity(
        &self,
        generics: &[GenericParam],
        te: &TypeExpr,
        mod_id: usize,
        depth: u8,
    ) -> usize {
        match &te.kind {
            TypeExprKind::Path { segs, args }
                if segs.len() == 1
                    && args.is_empty()
                    && generics.iter().any(
                        |g| matches!(g, GenericParam::Type { name, .. } if name == &segs[0]),
                    ) =>
            {
                0
            }
            TypeExprKind::Ref { inner, .. }
            | TypeExprKind::Ptr { inner, .. }
            | TypeExprKind::Slice(inner) => {
                1 + self.trait_target_specificity(generics, inner, mod_id, depth)
            }
            TypeExprKind::Array(elem, _) => {
                2 + self.trait_target_specificity(generics, elem, mod_id, depth)
            }
            TypeExprKind::Tuple(es) => {
                1 + es
                    .iter()
                    .map(|e| self.trait_target_specificity(generics, e, mod_id, depth))
                    .sum::<usize>()
            }
            TypeExprKind::Path { segs, args } => {
                let args_spec: usize = args
                    .iter()
                    .map(|a| match a {
                        GenericArg::Type(t) => {
                            self.trait_target_specificity(generics, t, mod_id, depth)
                        }
                        GenericArg::Const(_) => 1,
                    })
                    .sum();
                if depth < 4
                    && let Some(gid) = self.resolve_generic_type_path(segs, mod_id)
                {
                    let tpl = &self.generic_types[gid.0 as usize];
                    if let super::GenericTypeKind::Alias(aliased_te) = &tpl.kind {
                        return self.trait_target_specificity(
                            &tpl.generics,
                            aliased_te,
                            tpl.mod_id,
                            depth + 1,
                        ) + args_spec;
                    }
                }
                2 + args_spec
            }
            _ => 1,
        }
    }
}

fn type_expr_mentions_bare_self(te: &TypeExpr) -> bool {
    match &te.kind {
        TypeExprKind::Path { segs, args } => {
            if segs.len() == 1 && segs[0] == "Self" {
                return true;
            }
            args.iter().any(|ga| match ga {
                GenericArg::Type(t) => type_expr_mentions_bare_self(t),
                GenericArg::Const(_) => false,
            })
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Array(inner, _) => type_expr_mentions_bare_self(inner),
        TypeExprKind::Tuple(es) => es.iter().any(type_expr_mentions_bare_self),
        TypeExprKind::FnPtr { params, ret, .. } => {
            params.iter().any(type_expr_mentions_bare_self)
                || ret.as_deref().is_some_and(type_expr_mentions_bare_self)
        }
        TypeExprKind::DynTrait {
            args,
            assoc_bindings,
            ..
        } => {
            args.iter().any(|ga| match ga {
                GenericArg::Type(t) => type_expr_mentions_bare_self(t),
                GenericArg::Const(_) => false,
            }) || assoc_bindings
                .iter()
                .any(|(_, t)| type_expr_mentions_bare_self(t))
        }
        TypeExprKind::Qualified {
            self_ty,
            trait_args,
            args,
            ..
        } => {
            let root_is_bare_self = matches!(
                &self_ty.kind,
                TypeExprKind::Path { segs, args } if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
            );
            (!root_is_bare_self && type_expr_mentions_bare_self(self_ty))
                || trait_args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_mentions_bare_self(t),
                    GenericArg::Const(_) => false,
                })
                || args.iter().any(|ga| match ga {
                    GenericArg::Type(t) => type_expr_mentions_bare_self(t),
                    GenericArg::Const(_) => false,
                })
        }
        _ => false,
    }
}

fn is_dyn_dispatchable_method(f: &FnDecl) -> bool {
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

pub(super) fn blanket_target_param<'a>(
    generics: &[GenericParam],
    target: &'a TypeExpr,
) -> Option<&'a str> {
    if let TypeExprKind::Path { segs, args } = &target.kind
        && segs.len() == 1
        && args.is_empty()
    {
        let pname = segs[0].as_str();
        if generics
            .iter()
            .any(|g| matches!(g, GenericParam::Type { name, .. } if name == pname))
        {
            return Some(pname);
        }
    }
    None
}
