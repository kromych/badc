//! Automatic destructor (`Drop`) glue synthesis and HIR drop elaboration.

pub(super) mod elaborate;
mod glue;
pub(super) mod places;

use alloc::collections::BTreeSet;
use elaborate::DropElaborator;

use super::Sema;
use super::generics::{MonoArg, MonoFnKey, TraitId};
use crate::rust::ast::{ConstGenericParam, GenericParam, TypeGenericParam};
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::{TypeId, TypeKind};

impl Sema {
    pub(crate) fn drop_trait_id(&mut self) -> Option<TraitId> {
        if let Some(tid) = self.drop_trait_id {
            return Some(tid);
        }
        let cm = self.core_mod_id?;
        let &ops = self.modules[cm].submodules.get("ops")?;
        let &tid = self.modules[ops].traits.get("Drop")?;
        self.drop_trait_id = Some(tid);
        Some(tid)
    }

    fn is_in_core_mod(&self, mut mod_id: usize) -> bool {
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

    pub(crate) fn is_no_drop_wrapper(&self, ty: TypeId) -> bool {
        if let Some((gid, _)) = self.mono_type_origin.get(&ty) {
            let tpl = &self.generic_types[gid.0 as usize];
            if matches!(
                tpl.name.as_str(),
                "ManuallyDrop" | "MaybeUninit" | "PhantomData"
            ) && self.is_in_core_mod(tpl.mod_id)
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn has_explicit_drop_impl(&mut self, ty: TypeId) -> bool {
        let Some(drop_tid) = self.drop_trait_id() else {
            return false;
        };
        if self
            .local_trait_impl_methods
            .contains_key(&(ty, drop_tid, String::from("drop")))
        {
            return true;
        }
        self.type_implements_trait(ty, drop_tid)
    }

    pub(crate) fn type_needs_drop(&mut self, ty: TypeId) -> bool {
        if let Some(&cached) = self.needs_drop_cache.get(&ty) {
            return cached;
        }
        let mut visiting = BTreeSet::new();
        let mut hit_cycle = false;
        let res = self.type_needs_drop_rec(ty, &mut visiting, &mut hit_cycle);
        if !hit_cycle {
            self.needs_drop_cache.insert(ty, res);
        }
        res
    }

    pub(crate) fn type_is_non_copy_for_capture(&mut self, ty: TypeId) -> bool {
        let mut visiting = BTreeSet::new();
        self.type_is_non_copy_for_capture_rec(ty, &mut visiting)
    }

    fn type_is_non_copy_for_capture_rec(
        &mut self,
        ty: TypeId,
        visiting: &mut BTreeSet<TypeId>,
    ) -> bool {
        if self.type_needs_drop(ty) {
            return true;
        }
        if !visiting.insert(ty) {
            return false;
        }
        let res = match self.types.get(ty).clone() {
            TypeKind::Ref { mutable: true, .. } | TypeKind::DynTrait(_) => true,
            TypeKind::Unit
            | TypeKind::Never
            | TypeKind::Bool
            | TypeKind::Char
            | TypeKind::Int(_)
            | TypeKind::Float(_)
            | TypeKind::Str
            | TypeKind::Ref { mutable: false, .. }
            | TypeKind::Ptr { .. }
            | TypeKind::FnPtr(_)
            | TypeKind::Union(_) => false,
            TypeKind::Slice(elem) => self.type_is_non_copy_for_capture_rec(elem, visiting),
            TypeKind::Array { elem, len } => {
                len > 0 && self.type_is_non_copy_for_capture_rec(elem, visiting)
            }
            TypeKind::Tuple(tt) => tt
                .elems
                .iter()
                .any(|&e| self.type_is_non_copy_for_capture_rec(e, visiting)),
            TypeKind::Struct(st) => {
                self.closures.get(&ty).is_some_and(|ci| ci.consumes_env)
                    || st
                        .fields
                        .iter()
                        .any(|f| self.type_is_non_copy_for_capture_rec(f.ty, visiting))
            }
            TypeKind::Enum(et) => et.variants.iter().any(|v| {
                v.fields
                    .iter()
                    .any(|f| self.type_is_non_copy_for_capture_rec(f.ty, visiting))
            }),
        };
        visiting.remove(&ty);
        res
    }

    fn is_core_bitwise_clone_type(&self, ty: TypeId) -> bool {
        let Some(core_mod) = self.core_mod_id else {
            return false;
        };
        let Some(&(gid, _)) = self.mono_type_origin.get(&ty) else {
            return false;
        };
        let g = &self.generic_types[gid.0 as usize];
        let gmod = g.mod_id;
        let opt_mod = self.modules[core_mod].submodules.get("option").copied();
        let res_mod = self.modules[core_mod].submodules.get("result").copied();
        let ptr_mod = self.modules[core_mod].submodules.get("ptr").copied();
        let marker_mod = self.modules[core_mod].submodules.get("marker").copied();
        (Some(gmod) == opt_mod && g.name == "Option")
            || (Some(gmod) == res_mod && g.name == "Result")
            || (Some(gmod) == ptr_mod && g.name == "NonNull")
            || (Some(gmod) == marker_mod && g.name == "PhantomData")
    }

    fn has_derived_clone_impl(&mut self, ty: TypeId) -> bool {
        let Some(clone_tid) = self.core_trait_id("clone", "Clone") else {
            return false;
        };
        if self
            .local_trait_impl_methods
            .contains_key(&(ty, clone_tid, String::from("clone")))
        {
            return false;
        }
        let Some((impl_idx, _, _, _, _, _)) =
            self.find_trait_impl_method(ty, "clone", Some(clone_tid))
        else {
            return false;
        };
        self.derived_clone_impls.contains(&impl_idx)
    }

    pub(crate) fn type_is_bitwise_clone(&mut self, ty: TypeId) -> bool {
        if let Some(&cached) = self.bitwise_clone_cache.get(&ty) {
            return cached;
        }
        let mut visiting = BTreeSet::new();
        let mut hit_cycle = false;
        let res = self.type_is_bitwise_clone_rec(ty, &mut visiting, &mut hit_cycle);
        if !hit_cycle {
            self.bitwise_clone_cache.insert(ty, res);
        }
        res
    }

    fn type_is_bitwise_clone_rec(
        &mut self,
        ty: TypeId,
        visiting: &mut BTreeSet<TypeId>,
        hit_cycle: &mut bool,
    ) -> bool {
        if let Some(&cached) = self.bitwise_clone_cache.get(&ty) {
            return cached;
        }
        if !visiting.insert(ty) {
            *hit_cycle = true;
            return false;
        }
        let res = if self.type_needs_drop(ty) {
            false
        } else {
            match self.types.get(ty).clone() {
                TypeKind::Unit
                | TypeKind::Never
                | TypeKind::Bool
                | TypeKind::Char
                | TypeKind::Int(_)
                | TypeKind::Float(_)
                | TypeKind::Ptr { .. }
                | TypeKind::Ref { mutable: false, .. }
                | TypeKind::FnPtr(_) => true,
                TypeKind::Str
                | TypeKind::Slice(_)
                | TypeKind::Ref { mutable: true, .. }
                | TypeKind::DynTrait(_)
                | TypeKind::Union(_) => false,
                TypeKind::Array { elem, len } => {
                    len == 0 || self.type_is_bitwise_clone_rec(elem, visiting, hit_cycle)
                }
                TypeKind::Tuple(tt) => tt
                    .elems
                    .iter()
                    .all(|&e| self.type_is_bitwise_clone_rec(e, visiting, hit_cycle)),
                TypeKind::Struct(st) => {
                    (self.is_core_bitwise_clone_type(ty) || self.has_derived_clone_impl(ty))
                        && st
                            .fields
                            .iter()
                            .all(|f| self.type_is_bitwise_clone_rec(f.ty, visiting, hit_cycle))
                }
                TypeKind::Enum(et) => {
                    (self.is_core_bitwise_clone_type(ty) || self.has_derived_clone_impl(ty))
                        && et.variants.iter().all(|v| {
                            v.fields
                                .iter()
                                .all(|f| self.type_is_bitwise_clone_rec(f.ty, visiting, hit_cycle))
                        })
                }
            }
        };
        visiting.remove(&ty);
        res
    }

    fn type_needs_drop_rec(
        &mut self,
        ty: TypeId,
        visiting: &mut BTreeSet<TypeId>,
        hit_cycle: &mut bool,
    ) -> bool {
        if let Some(&cached) = self.needs_drop_cache.get(&ty) {
            return cached;
        }
        if !visiting.insert(ty) {
            *hit_cycle = true;
            return false;
        }
        let res = if self.is_no_drop_wrapper(ty) {
            false
        } else if self.box_inner_ty(ty).is_some() {
            true
        } else {
            match self.types.get(ty).clone() {
                TypeKind::Unit
                | TypeKind::Never
                | TypeKind::Bool
                | TypeKind::Char
                | TypeKind::Int(_)
                | TypeKind::Float(_)
                | TypeKind::Str
                | TypeKind::Ref { .. }
                | TypeKind::Ptr { .. }
                | TypeKind::FnPtr(_) => false,
                TypeKind::DynTrait(_) => true,
                TypeKind::Slice(elem) => self.type_needs_drop_rec(elem, visiting, hit_cycle),
                TypeKind::Array { elem, len } => {
                    len > 0 && self.type_needs_drop_rec(elem, visiting, hit_cycle)
                }
                TypeKind::Tuple(tt) => tt
                    .elems
                    .iter()
                    .any(|&e| self.type_needs_drop_rec(e, visiting, hit_cycle)),
                TypeKind::Union(_) => self.has_explicit_drop_impl(ty),
                TypeKind::Struct(st) => {
                    self.has_explicit_drop_impl(ty)
                        || st
                            .fields
                            .iter()
                            .any(|f| self.type_needs_drop_rec(f.ty, visiting, hit_cycle))
                }
                TypeKind::Enum(et) => {
                    self.has_explicit_drop_impl(ty)
                        || et.variants.iter().any(|v| {
                            v.fields
                                .iter()
                                .any(|f| self.type_needs_drop_rec(f.ty, visiting, hit_cycle))
                        })
                }
            }
        };
        visiting.remove(&ty);
        if !*hit_cycle {
            self.needs_drop_cache.insert(ty, res);
        }
        res
    }

    pub(super) fn resolve_drop_impl_fn(
        &mut self,
        ty: TypeId,
        span: Span,
    ) -> Result<Option<FnId>, RustError> {
        let Some(drop_tid) = self.drop_trait_id() else {
            return Ok(None);
        };
        if let Some(&fid) = self
            .local_trait_impl_methods
            .get(&(ty, drop_tid, String::from("drop")))
        {
            return Ok(Some(fid));
        }
        let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
            self.find_trait_impl_method(ty, "drop", Some(drop_tid))
        else {
            return Ok(None);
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
                method_name: String::from("drop"),
            },
            mono_args,
            fn_mod,
            fn_file,
            Some(ty),
            &fdecl,
            &fattrs,
            impl_subst,
            span,
        )?;
        Ok(Some(fid))
    }

    pub(crate) fn resolve_global_allocator(&mut self) {
        let Some(gid) = self.global_allocator_static else {
            return;
        };
        let Some(cm) = self.core_mod_id else {
            return;
        };
        let Some(&am) = self.modules[cm].submodules.get("alloc") else {
            return;
        };
        let Some(&ga_tid) = self.modules[am].traits.get("GlobalAlloc") else {
            return;
        };
        let ty = self.globals[gid.0 as usize].ty;
        if let Some(&sys_ty) = self.modules[am].types.get("System")
            && ty == sys_ty
        {
            return;
        }
        let mut resolve_method = |mname: &str| -> Option<FnId> {
            let (impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file) =
                self.find_trait_impl_method(ty, mname, Some(ga_tid))?;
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
            self.instantiate_mono_fn(
                MonoFnKey::TraitMethod {
                    impl_idx,
                    method_name: String::from(mname),
                },
                mono_args,
                fn_mod,
                fn_file,
                Some(ty),
                &fdecl,
                &fattrs,
                impl_subst,
                Span::DUMMY,
            )
            .ok()
        };
        let Some(alloc_fn) = resolve_method("alloc") else {
            return;
        };
        let Some(dealloc_fn) = resolve_method("dealloc") else {
            return;
        };
        self.global_allocator = Some(HirGlobalAllocator {
            global: gid,
            alloc_fn,
            dealloc_fn,
        });
    }

    pub(super) fn resolve_core_alloc_free(&self) -> Option<ExternFnId> {
        let cm = self.core_mod_id?;
        let &am = self.modules[cm].submodules.get("alloc")?;
        self.modules[am].extern_fns.get("free").copied()
    }

    pub(super) fn adjust_free_ptr_expr(
        &mut self,
        ptr_u8: HirExpr,
        elem_ty: TypeId,
        span: Span,
    ) -> HirExpr {
        if self.config.target.is_windows() && self.types.align_of(elem_ty) > 16 {
            let u8_ptr = self.types.intern_ptr(true, crate::rust::types::TY_U8);
            let ptr_to_u8_ptr = self.types.intern_ptr(false, u8_ptr);
            let as_usize = HirExpr {
                kind: HirExprKind::Cast {
                    expr: alloc::boxed::Box::new(ptr_u8),
                },
                ty: crate::rust::types::TY_USIZE,
                span,
            };
            let hdr_addr = HirExpr {
                kind: HirExprKind::Binary {
                    op: crate::rust::ast::BinOpKind::Sub,
                    lhs: alloc::boxed::Box::new(as_usize),
                    rhs: alloc::boxed::Box::new(HirExpr {
                        kind: HirExprKind::IntLit(8),
                        ty: crate::rust::types::TY_USIZE,
                        span,
                    }),
                },
                ty: crate::rust::types::TY_USIZE,
                span,
            };
            let hdr_ptr = HirExpr {
                kind: HirExprKind::Cast {
                    expr: alloc::boxed::Box::new(hdr_addr),
                },
                ty: ptr_to_u8_ptr,
                span,
            };
            HirExpr {
                kind: HirExprKind::Unary {
                    op: crate::rust::ast::UnaryOp::Deref,
                    expr: alloc::boxed::Box::new(hdr_ptr),
                },
                ty: u8_ptr,
                span,
            }
        } else {
            ptr_u8
        }
    }

    fn drain_mono_and_rpit(&mut self) {
        loop {
            while let Some(pf) = self.mono_worklist.pop_front() {
                let fpath = self.files[pf.file.0 as usize].path.clone();
                let subst = pf.subst.clone();
                let res = if let Some(s) = subst {
                    self.push_subst(s);
                    let r = self.check_fn_body(pf);
                    self.pop_subst();
                    r
                } else {
                    self.check_fn_body(pf)
                };
                match res {
                    Ok(hf) => self.completed_hir_fns.push(hf),
                    Err(mut e) => {
                        if e.file.is_none() {
                            e.file = Some(fpath);
                        }
                        self.errors.push(e);
                    }
                }
            }
            let next_rpit = self
                .pending_rpit_fns
                .iter()
                .find(|(_, pf)| self.modules[pf.mod_id].crate_root == 0)
                .map(|(&fid, _)| fid);
            if let Some(fid) = next_rpit {
                if let Err(e) = self.ensure_rpit_fn_checked(fid) {
                    self.pending_rpit_fns.remove(&fid);
                    self.fn_sigs[fid.0 as usize].needs_rpit_body = false;
                    self.errors.push(e);
                }
            } else {
                break;
            }
        }
    }

    pub(crate) fn elaborate_all_drops(&mut self) -> Result<(), RustError> {
        let mut vt_done = 0usize;
        let mut fn_done = 0usize;
        loop {
            let vt_count = self.vtables.len();
            for i in vt_done..vt_count {
                if self
                    .pruned_vtables_keep
                    .as_ref()
                    .is_some_and(|keep| keep.get(i).copied() == Some(false))
                {
                    continue;
                }
                let cty = self.vtable_concrete_tys[i];
                if let Some(df) = self.get_or_create_drop_glue(cty, Span::DUMMY)? {
                    self.vtables[i].drop_fn = Some(df);
                }
            }
            vt_done = vt_count;
            let pre = fn_done;
            self.elaborate_pending_drops_from(pre)?;
            fn_done = self.completed_hir_fns.len();
            if self.vtables.len() == vt_done
                && self.mono_worklist.is_empty()
                && !self.resurrect_all_reachable_discarded_fns()
            {
                break;
            }
        }
        Ok(())
    }

    pub(crate) fn elaborate_pending_drops_from(
        &mut self,
        start_idx: usize,
    ) -> Result<(), RustError> {
        self.drain_mono_and_rpit();

        let mut idx = start_idx;
        while idx < self.completed_hir_fns.len() {
            let hfn_ref = &self.completed_hir_fns[idx];
            let fid = hfn_ref.id;
            let is_pruned_empty = hfn_ref.locals.is_empty()
                && hfn_ref.body.stmts.is_empty()
                && hfn_ref.body.tail.is_none();
            let skip = is_pruned_empty
                || self.drop_glue_fn_ids.contains(&fid)
                || self.is_raw_core_mem_fn(hfn_ref);
            if !skip {
                let placeholder = HirFn {
                    id: fid,
                    name: alloc::string::String::new(),
                    link_name: alloc::string::String::new(),
                    is_exported: false,
                    is_c_abi: false,
                    is_inline: false,
                    is_always_inline: false,
                    is_noinline: false,
                    is_cold: false,
                    params: alloc::vec::Vec::new(),
                    ret: crate::rust::types::TY_UNIT,
                    locals: alloc::vec::Vec::new(),
                    body: HirBlock {
                        stmts: alloc::vec::Vec::new(),
                        tail: None,
                        ty: crate::rust::types::TY_UNIT,
                        span: Span::DUMMY,
                    },
                    async_meta: None,
                    file: crate::rust::types::FileId(0),
                    span: Span::DUMMY,
                };
                let mut hfn = core::mem::replace(&mut self.completed_hir_fns[idx], placeholder);
                Self::flatten_one_async_fn(&self.types, &mut hfn);
                let res = self.elaborate_fn_drops(&mut hfn);
                self.completed_hir_fns[idx] = hfn;
                res?;
                self.drain_mono_and_rpit();
            }
            idx += 1;
        }
        Ok(())
    }

    fn is_raw_core_mem_fn(&self, hfn: &HirFn) -> bool {
        let is_core = self
            .files
            .get(hfn.file.0 as usize)
            .is_some_and(|f| f.path == "<core>");
        is_core
            && matches!(
                hfn.name.as_str(),
                "forget"
                    | "swap"
                    | "replace"
                    | "write"
                    | "read"
                    | "copy"
                    | "copy_nonoverlapping"
                    | "transmute_copy"
                    | "assume_init"
                    | "assume_init_read"
                    | "into_inner"
                    | "take"
            )
    }

    fn elaborate_fn_drops(&mut self, hfn: &mut HirFn) -> Result<(), RustError> {
        // Fast path: skip functions that never touch any type needing drop.
        if !self.fn_touches_drop(hfn) {
            return Ok(());
        }
        let is_async = hfn.async_meta.is_some();
        let fid = hfn.id;
        let mut elab = DropElaborator::new(self, hfn)?;
        elab.run()?;
        if is_async {
            let info = core::mem::take(&mut elab.drop_info);
            drop(elab);
            self.async_cancel_drops.insert(fid, info);
        }
        Ok(())
    }

    fn fn_touches_drop(&mut self, hfn: &HirFn) -> bool {
        for l in &hfn.locals {
            if self.type_needs_drop(l.ty) {
                return true;
            }
        }
        self.block_touches_drop(&hfn.body)
    }

    fn block_touches_drop(&mut self, blk: &HirBlock) -> bool {
        if self.type_needs_drop(blk.ty) {
            return true;
        }
        for st in &blk.stmts {
            match st {
                HirStmt::Let { pat, init, .. } => {
                    if self.type_needs_drop(pat.ty) {
                        return true;
                    }
                    if let Some(ie) = init
                        && self.expr_touches_drop(ie)
                    {
                        return true;
                    }
                }
                HirStmt::Expr { expr, .. } => {
                    if self.expr_touches_drop(expr) {
                        return true;
                    }
                }
                HirStmt::StorageDead { .. } => {}
            }
        }
        blk.tail
            .as_deref()
            .is_some_and(|t| self.expr_touches_drop(t))
    }

    fn expr_touches_drop(&mut self, expr: &HirExpr) -> bool {
        if self.type_needs_drop(expr.ty) {
            return true;
        }
        match &expr.kind {
            HirExprKind::Block { block, .. } => self.block_touches_drop(block),
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.expr_touches_drop(cond)
                    || self.block_touches_drop(then_blk)
                    || else_expr
                        .as_deref()
                        .is_some_and(|e| self.expr_touches_drop(e))
            }
            HirExprKind::Match(m) => {
                self.expr_touches_drop(&m.scrutinee)
                    || m.arms.iter().any(|a| {
                        a.guard.as_ref().is_some_and(|g| self.expr_touches_drop(g))
                            || self.expr_touches_drop(&a.body)
                    })
            }
            HirExprKind::Loop { body, .. } => self.block_touches_drop(body),
            HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
                value.as_deref().is_some_and(|v| self.expr_touches_drop(v))
            }
            HirExprKind::Unary { expr: e, .. }
            | HirExprKind::Cast { expr: e }
            | HirExprKind::UnsizeToDyn { expr: e, .. }
            | HirExprKind::DynUpcast { expr: e, .. }
            | HirExprKind::Transmute(e)
            | HirExprKind::UnionInit { value: e, .. }
            | HirExprKind::ArrayRepeat { value: e, .. }
            | HirExprKind::Field { base: e, .. }
            | HirExprKind::UnionField { base: e, .. }
            | HirExprKind::ArrayToSlice { array_ptr: e, .. }
            | HirExprKind::DropBoxDyn { ptr: e, .. }
            | HirExprKind::SliceLen(e)
            | HirExprKind::SlicePtr(e) => self.expr_touches_drop(e),
            HirExprKind::Await(aw) => self.expr_touches_drop(&aw.into_fut),
            HirExprKind::MakeSlice { ptr, len } => {
                self.expr_touches_drop(ptr) || self.expr_touches_drop(len)
            }
            HirExprKind::PtrWrite { dst, val, .. } => {
                self.expr_touches_drop(dst) || self.expr_touches_drop(val)
            }
            HirExprKind::InlineAsm(asm) => {
                asm.operands.iter().any(|op| match op {
                    HirAsmOperand::In { expr, .. } => self.expr_touches_drop(expr),
                    HirAsmOperand::Out { place, .. } => {
                        place.as_ref().is_some_and(|p| self.expr_touches_drop(p))
                    }
                    HirAsmOperand::InOut {
                        in_expr, out_place, ..
                    } => {
                        self.expr_touches_drop(in_expr)
                            || out_place
                                .as_ref()
                                .is_some_and(|p| self.expr_touches_drop(p))
                    }
                }) || asm.labels.iter().any(|b| self.block_touches_drop(b))
            }
            HirExprKind::AtomicOp(ao) => {
                ao.ptr.as_deref().is_some_and(|e| self.expr_touches_drop(e))
                    || ao.val.as_deref().is_some_and(|e| self.expr_touches_drop(e))
                    || ao
                        .val2
                        .as_deref()
                        .is_some_and(|e| self.expr_touches_drop(e))
            }
            HirExprKind::Binary { lhs, rhs, .. }
            | HirExprKind::Assign { lhs, rhs }
            | HirExprKind::CompoundAssign { lhs, rhs, .. }
            | HirExprKind::Index {
                base: lhs,
                index: rhs,
            } => self.expr_touches_drop(lhs) || self.expr_touches_drop(rhs),
            HirExprKind::AssertEq(ae) => {
                self.expr_touches_drop(&ae.lhs) || self.expr_touches_drop(&ae.rhs)
            }
            HirExprKind::CallDirect { args, .. }
            | HirExprKind::CallExtern { args, .. }
            | HirExprKind::TupleInit(args)
            | HirExprKind::ArrayInit(args) => args.iter().any(|a| self.expr_touches_drop(a)),
            HirExprKind::FormatPrint(fp) => fp.args.iter().any(|a| self.expr_touches_drop(a)),
            HirExprKind::Panic(p) => p.args.iter().any(|a| self.expr_touches_drop(a)),
            HirExprKind::CallIndirect(ci) => {
                self.expr_touches_drop(&ci.callee)
                    || ci.args.iter().any(|a| self.expr_touches_drop(a))
            }
            HirExprKind::DynMethodCall(dmc) => {
                self.expr_touches_drop(&dmc.receiver)
                    || dmc.args.iter().any(|a| self.expr_touches_drop(a))
            }
            HirExprKind::StructInit { fields } => {
                fields.iter().any(|(_, e)| self.expr_touches_drop(e))
            }
            HirExprKind::EnumInit(ei) => ei.fields.iter().any(|(_, e)| self.expr_touches_drop(e)),
            HirExprKind::Slice {
                base, start, end, ..
            } => {
                self.expr_touches_drop(base)
                    || start.as_deref().is_some_and(|e| self.expr_touches_drop(e))
                    || end.as_deref().is_some_and(|e| self.expr_touches_drop(e))
            }
            HirExprKind::BuiltinInt { lhs, rhs, .. }
            | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                self.expr_touches_drop(lhs)
                    || rhs.as_deref().is_some_and(|e| self.expr_touches_drop(e))
            }
            _ => false,
        }
    }
}
