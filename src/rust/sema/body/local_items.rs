//! Function-local item hoisting (`prepass_local_items`) and local item checking.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::sema::generics::*;
use crate::rust::types::*;

use super::BodyChecker;

impl<'a> BodyChecker<'a> {
    fn collect_flat_local_items<'b>(stmts: &'b [Stmt], out: &mut Vec<&'b Item>) {
        for st in stmts {
            if let StmtKind::Item(item) = &st.kind {
                if let ItemKind::Const(c) = &item.kind
                    && c.name == "_"
                    && let ExprKind::Block { block: cb, .. } = &c.init.kind
                    && cb.stmts.iter().any(|s| matches!(s.kind, StmtKind::Item(_)))
                {
                    Self::collect_flat_local_items(&cb.stmts, out);
                    continue;
                }
                out.push(item);
            }
        }
    }

    #[inline(never)]
    pub(super) fn prepass_local_items(&mut self, block: &Block) -> Result<(), RustError> {
        let prev_local_block_span = self.cur_local_block_span;
        self.cur_local_block_span = block.span;
        let res = self.prepass_local_items_inner(block);
        self.cur_local_block_span = prev_local_block_span;
        res
    }

    fn prepass_local_items_inner(&mut self, block: &Block) -> Result<(), RustError> {
        let mut flat_items: Vec<&Item> = Vec::new();
        Self::collect_flat_local_items(&block.stmts, &mut flat_items);
        let item_rank = |k: &ItemKind| -> u8 {
            match k {
                ItemKind::Use(_) | ItemKind::ExternCrate(_) => 0,
                ItemKind::Mod(_) => 1,
                ItemKind::TypeAlias(_) => 2,
                ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Union(_) => 3,
                ItemKind::Trait(_) => 4,
                ItemKind::Fn(f) if f.is_const => 4,
                ItemKind::Impl(imp) if imp.trait_path.is_some() => 5,
                ItemKind::Impl(_) => 5,
                ItemKind::Fn(_) | ItemKind::ExternBlock(_) => 5,
                ItemKind::Const(_) => 6,
                ItemKind::Static(_) => 7,
                ItemKind::MacroDef(_) | ItemKind::GlobalAsm(_) => 8,
            }
        };
        let local_wl_start = self.sema.mono_worklist.len();
        let local_ti_start = self.sema.trait_impls.len();
        let local_gi_start = self.sema.generic_impls.len();
        let local_gt_start = self.sema.generic_types.len();
        let mut done_consts = vec![false; flat_items.len()];
        let mut done_enums = vec![false; flat_items.len()];
        let types_before_local_structs = self.sema.types.len();
        let mut reserved_structs: Vec<(usize, TypeId)> = Vec::new();
        let mut pre_reg_trait_impls: Vec<Option<usize>> = vec![None; flat_items.len()];
        let mut pre_reg_traits = vec![false; flat_items.len()];
        for rank in 0..=7 {
            if rank == 2 {
                // Pre-register pure unit enums before local type aliases so
                // `type TagPrim = SizeToTag<{ size_of::<Tag>() }>` resolves `Tag`.
                for (si, item) in flat_items.iter().enumerate() {
                    if let ItemKind::Enum(e) = &item.kind
                        && e.generics.is_empty()
                        && e.variants
                            .iter()
                            .all(|v| matches!(v.kind, StructKind::Unit))
                        && !done_enums[si]
                        && self.check_local_item(item).is_ok()
                    {
                        done_enums[si] = true;
                    }
                }
            }
            if rank == 3 {
                // Pre-register local traits before trait impl headers so `trait T; impl T for S`
                // resolves `T` even when pre-registered for associated-type fields.
                for (si, item) in flat_items.iter().enumerate() {
                    if matches!(item.kind, ItemKind::Trait(_)) {
                        self.check_local_item(item)?;
                        pre_reg_traits[si] = true;
                    }
                }
                // Pre-register placeholder shells for non-generic local structs and
                // trait impl headers so associated-type fields like `<Self as PublicFlags>::Internal`
                // resolve regardless of declaration order (e.g. local `bitflags!`).
                for (si, item) in flat_items.iter().enumerate() {
                    if let ItemKind::Struct(s) = &item.kind
                        && s.generics.is_empty()
                        && !self.sema.local_item_types.contains_key(&(
                            self.file,
                            self.self_ty,
                            self.cur_local_block_span,
                            s.span,
                            s.name.clone(),
                        ))
                    {
                        let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                        let tid = self.sema.types.push(TypeKind::Struct(alloc::rc::Rc::new(
                            StructType {
                                name: s.name.clone(),
                                is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                                repr,
                                fields: Vec::new(),
                                size: 0,
                                align: 1,
                            },
                        )));
                        self.sema.local_item_types.insert(
                            (
                                self.file,
                                self.self_ty,
                                self.cur_local_block_span,
                                s.span,
                                s.name.clone(),
                            ),
                            tid,
                        );
                        let prev = self.sema.modules[self.mod_id]
                            .types
                            .insert(s.name.clone(), tid);
                        if let Some(r) = self.local_type_restores.last_mut() {
                            r.push((s.name.clone(), prev));
                        }
                        reserved_structs.push((si, tid));
                    }
                }
                let unreg_local_type_names: alloc::collections::BTreeSet<&str> = flat_items
                    .iter()
                    .enumerate()
                    .filter_map(|(si, it)| match &it.kind {
                        ItemKind::Enum(e) => Some(e.name.as_str()),
                        ItemKind::Union(u) => Some(u.name.as_str()),
                        ItemKind::TypeAlias(__ta) => {
                            let TypeAliasDecl { name, .. } = __ta.as_ref();
                            Some(name.as_str())
                        }
                        ItemKind::Struct(s)
                            if !reserved_structs.iter().any(|&(rsi, _)| rsi == si) =>
                        {
                            Some(s.name.as_str())
                        }
                        _ => None,
                    })
                    .collect();
                for (si, item) in flat_items.iter().enumerate() {
                    if let ItemKind::Impl(imp) = &item.kind
                        && let Some((ref tpath, _)) = imp.trait_path
                    {
                        let trait_id = self.sema.resolve_trait_path(tpath, self.mod_id);
                        let target_shadowed_by_local = matches!(
                            &imp.target.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1
                                    && args.is_empty()
                                    && unreg_local_type_names.contains(segs[0].as_str())
                        );
                        let resolved_target =
                            if imp.generics.is_empty() && !target_shadowed_by_local {
                                self.sema
                                    .resolve_type(&imp.target, self.mod_id, self.self_ty)
                                    .ok()
                            } else {
                                None
                            };
                        if self.sema.local_impl_spans.insert((
                            self.file,
                            self.self_ty,
                            self.cur_local_block_span,
                            imp.span,
                            local_impl_dedup_key(imp),
                        )) {
                            let ti_idx = self.sema.trait_impls.len();
                            self.sema.trait_impls.push(
                                crate::rust::sema::generics::TraitImplTemplate {
                                    mod_id: self.mod_id,
                                    file: self.file,
                                    trait_id,
                                    resolved_target,
                                    block: alloc::rc::Rc::new(imp.as_ref().clone()),
                                },
                            );
                            pre_reg_trait_impls[si] = Some(ti_idx);
                        } else {
                            pre_reg_trait_impls[si] = Some(usize::MAX);
                        }
                    }
                }
                // Preliminarily evaluate local `const` items whose types already resolve
                // before local `enum`/`struct` items so enum discriminants (`Bar = QUUX`)
                // and array lengths can reference them.
                for (si, item) in flat_items.iter().enumerate() {
                    if matches!(item.kind, ItemKind::Const(_))
                        && !done_consts[si]
                        && self.check_local_item(item).is_ok()
                    {
                        done_consts[si] = true;
                    }
                }
            }
            if rank == 7 {
                // Pre-register all block-scoped `static` items before evaluating their
                // initializers so self-referencing and mutually recursive statics
                // (e.g. `tracing`'s `static __CALLSITE` + nested `static META`) resolve.
                let mut pre_statics: Vec<(usize, GlobalId, TypeId)> = Vec::new();
                for (si, item) in flat_items.iter().enumerate() {
                    if let ItemKind::Static(s) = &item.kind {
                        let ty = self.sema.resolve_type(&s.ty, self.mod_id, self.self_ty)?;
                        let gid = GlobalId(self.sema.globals.len() as u32);
                        let link_name = format!("__rs_lstatic_{}_{}", gid.0, s.name);
                        self.sema.globals.push(HirGlobal {
                            id: gid,
                            name: s.name.clone(),
                            link_name,
                            ty,
                            is_mut: s.is_mut,
                            is_extern: s.init.is_none(),
                            is_exported: false,
                            is_thread_local: crate::rust::sema::resolve::has_attr(
                                &item.attrs,
                                "thread_local",
                            ),
                            is_used: crate::rust::sema::resolve::has_attr(&item.attrs, "used"),
                            link_section: crate::rust::sema::resolve::attr_str(
                                &item.attrs,
                                "link_section",
                            )
                            .map(crate::rust::sema::resolve::normalize_link_section),
                            init: HirGlobalInit::Zero,
                            file: self.file,
                            span: s.span,
                        });
                        let prev = self.sema.modules[self.mod_id]
                            .statics
                            .insert(s.name.clone(), (gid, ty));
                        if let Some(r) = self.local_static_restores.last_mut() {
                            r.push((s.name.clone(), prev));
                        }
                        pre_statics.push((si, gid, ty));
                    }
                }
                for (si, gid, ty) in pre_statics {
                    if let ItemKind::Static(s) = &flat_items[si].kind
                        && let Some(init_expr) = &s.init
                    {
                        let (cv, _) = self.sema.eval_const_expr(
                            init_expr,
                            Some(ty),
                            self.mod_id,
                            self.self_ty,
                        )?;
                        self.sema.static_vals.insert(gid, cv.clone());
                        let sz = self.sema.types.size_of(ty) as usize;
                        let mut bytes = vec![0u8; sz];
                        let mut relocs = Vec::new();
                        cv.encode(&self.sema.types, ty, 0, &mut bytes, &mut relocs);
                        self.sema.globals[gid.0 as usize].init =
                            if bytes.iter().all(|&b| b == 0) && relocs.is_empty() {
                                HirGlobalInit::Zero
                            } else {
                                HirGlobalInit::Bytes { bytes, relocs }
                            };
                    }
                }
                continue;
            }
            for (si, item) in flat_items.iter().enumerate() {
                if item_rank(&item.kind) == rank {
                    if done_consts[si] || done_enums[si] || pre_reg_traits[si] {
                        continue;
                    }
                    if rank == 3 && reserved_structs.iter().any(|&(rsi, _)| rsi == si) {
                        continue;
                    }
                    if rank == 5
                        && let Some(ti_idx) = pre_reg_trait_impls[si]
                        && let ItemKind::Impl(imp) = &item.kind
                        && let Some((ref tpath, ref targs)) = imp.trait_path
                    {
                        let trait_id = self.sema.resolve_trait_path(tpath, self.mod_id);
                        let resolved_target = if imp.generics.is_empty() {
                            self.sema
                                .resolve_type(&imp.target, self.mod_id, self.self_ty)
                                .ok()
                        } else {
                            None
                        };
                        if let Some(target_ty) = resolved_target {
                            if ti_idx < self.sema.trait_impls.len() {
                                if self.sema.trait_impls[ti_idx].resolved_target != Some(target_ty)
                                {
                                    self.sema.trait_impls[ti_idx].resolved_target = Some(target_ty);
                                    if ti_idx < self.sema.trait_impl_index_len {
                                        self.sema.clear_trait_impl_indices();
                                    }
                                }
                            } else if !targs.is_empty()
                                || !self.sema.trait_impls.iter().any(|existing| {
                                    existing.trait_id == trait_id
                                        && existing.resolved_target == Some(target_ty)
                                })
                            {
                                self.sema.trait_impls.push(
                                    crate::rust::sema::generics::TraitImplTemplate {
                                        mod_id: self.mod_id,
                                        file: self.file,
                                        trait_id,
                                        resolved_target: Some(target_ty),
                                        block: alloc::rc::Rc::new(imp.as_ref().clone()),
                                    },
                                );
                            }
                            if targs.is_empty() {
                                for sub in &imp.items {
                                    if let ItemKind::Fn(f) = &sub.kind
                                        && f.generics.is_empty()
                                    {
                                        let fid = self.sema.register_local_fn(
                                            self.mod_id,
                                            self.file,
                                            Some(target_ty),
                                            f,
                                            &sub.attrs,
                                        )?;
                                        if let Some(tid) = trait_id {
                                            self.sema
                                                .local_trait_impl_methods
                                                .insert((target_ty, tid, f.name.clone()), fid);
                                            self.sema.needs_drop_cache.clear();
                                        }
                                        self.sema.insert_inherent_method_if_vacant(
                                            target_ty,
                                            f.name.clone(),
                                            fid,
                                        );
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    self.check_local_item(item)?;
                }
            }
            if rank == 3 && !reserved_structs.is_empty() {
                let mut flists = Vec::new();
                for &(si, tid) in &reserved_structs {
                    let item = flat_items[si];
                    if let ItemKind::Struct(s) = &item.kind {
                        let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                        let mut flist = Vec::new();
                        match &s.kind {
                            StructKind::Unit => {}
                            StructKind::Tuple(tfs) => {
                                for (i, tf) in tfs.iter().enumerate() {
                                    let ft =
                                        self.sema.resolve_type(&tf.ty, self.mod_id, Some(tid))?;
                                    flist.push((format!("{i}"), ft));
                                }
                            }
                            StructKind::Named(nfs) => {
                                for nf in nfs {
                                    let ft =
                                        self.sema.resolve_type(&nf.ty, self.mod_id, Some(tid))?;
                                    flist.push((nf.name.clone(), ft));
                                    if let Some(def) = &nf.default {
                                        self.sema.struct_field_defaults.insert(
                                            (tid, nf.name.clone()),
                                            (def.clone(), self.mod_id),
                                        );
                                    }
                                }
                            }
                        }
                        flists.push((tid, repr, flist));
                    }
                }
                for _ in 0..4 {
                    let mut changed = false;
                    for (tid, repr, flist) in &flists {
                        let (fields, size, align) = self.sema.types.layout_fields(flist, *repr);
                        if let TypeKind::Struct(st) = self.sema.types.get_mut(*tid) {
                            let st = alloc::rc::Rc::make_mut(st);
                            if st.size != size
                                || st.align != align
                                || st.fields.len() != fields.len()
                            {
                                changed = true;
                            }
                            st.fields = fields;
                            st.size = size;
                            st.align = align;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                for _ in 0..8 {
                    if !self
                        .sema
                        .types
                        .recompute_aggregate_layouts_from(types_before_local_structs)
                    {
                        break;
                    }
                }
                self.sema.needs_drop_cache.clear();
                for &(si, tid) in &reserved_structs {
                    let item = flat_items[si];
                    if let ItemKind::Struct(s) = &item.kind {
                        if crate::rust::sema::has_derive(&item.attrs, "PartialEq")
                            || crate::rust::sema::has_derive(&item.attrs, "Eq")
                        {
                            self.sema.derived_partial_eq.insert(tid);
                        }
                        if !item.attrs.is_empty() {
                            self.sema.synthesize_derives_for(
                                self.mod_id,
                                self.file,
                                &item.attrs,
                                &crate::rust::sema::derive::DeriveDecl::Struct(s.as_ref().clone()),
                                Some(tid),
                            );
                        }
                    }
                }
            }
            if rank == 1 || rank == 3 || rank == 5 {
                for item in &flat_items {
                    if matches!(item.kind, ItemKind::Use(_)) {
                        self.check_local_item(item)?;
                    }
                }
            }
            if rank == 5 {
                for item in &flat_items {
                    if let ItemKind::Impl(imp) = &item.kind
                        && imp.trait_path.is_none()
                        && imp.generics.is_empty()
                        && let Ok(target_ty) =
                            self.sema
                                .resolve_type(&imp.target, self.mod_id, self.self_ty)
                    {
                        for sub in &imp.items {
                            if let ItemKind::Const(c) = &sub.kind
                                && !self.sema.contains_inherent_const(target_ty, &c.name)
                            {
                                let cty =
                                    self.sema
                                        .resolve_type(&c.ty, self.mod_id, Some(target_ty))?;
                                let (cv, _) = self.sema.eval_const_expr(
                                    &c.init,
                                    Some(cty),
                                    self.mod_id,
                                    Some(target_ty),
                                )?;
                                self.sema.insert_inherent_const(
                                    target_ty,
                                    c.name.clone(),
                                    (cv, cty),
                                );
                            }
                        }
                    }
                }
            }
        }
        if (self.sema.trait_impls.len() > local_ti_start
            || self.sema.generic_impls.len() > local_gi_start
            || self.sema.generic_types.len() > local_gt_start)
            && flat_items.iter().any(|it| {
                matches!(
                    it.kind,
                    ItemKind::Struct(_)
                        | ItemKind::Enum(_)
                        | ItemKind::Union(_)
                        | ItemKind::TypeAlias(_)
                        | ItemKind::Use(_)
                        | ItemKind::ExternCrate(_)
                        | ItemKind::Trait(_)
                )
            })
        {
            let snap_mod_id = self.sema.modules.len();
            let snap_mod = self.sema.modules[self.mod_id].clone();
            self.sema.modules.push(snap_mod);
            let mut updated_ti = false;
            for ti in local_ti_start..self.sema.trait_impls.len() {
                if self.sema.trait_impls[ti].mod_id == self.mod_id {
                    self.sema.trait_impls[ti].mod_id = snap_mod_id;
                    updated_ti = true;
                }
            }
            for gi in local_gi_start..self.sema.generic_impls.len() {
                if self.sema.generic_impls[gi].mod_id == self.mod_id {
                    self.sema.generic_impls[gi].mod_id = snap_mod_id;
                }
            }
            for gt in local_gt_start..self.sema.generic_types.len() {
                if self.sema.generic_types[gt].mod_id == self.mod_id {
                    alloc::rc::Rc::make_mut(&mut self.sema.generic_types[gt]).mod_id = snap_mod_id;
                }
            }
            if updated_ti && self.sema.trait_impl_index_len > local_ti_start {
                self.sema.clear_trait_impl_indices();
            }
        }
        if self.sema.mono_worklist.len() > local_wl_start {
            self.drain_local_worklist(local_wl_start, false);
        }
        Ok(())
    }

    fn check_local_item(&mut self, item: &Item) -> Result<(), RustError> {
        match &item.kind {
            ItemKind::Const(c) => {
                let ty = self.sema.resolve_type(&c.ty, self.mod_id, self.self_ty)?;
                let prev_touched = self.sema.const_eval_touched_async;
                self.sema.const_eval_touched_async = false;
                let (cv, _) =
                    self.sema
                        .eval_const_expr(&c.init, Some(ty), self.mod_id, self.self_ty)?;
                let touched = self.sema.const_eval_touched_async;
                self.sema.const_eval_touched_async = prev_touched || touched;
                let stored_cv = if touched
                    && !self.sema.async_layouts_finalized
                    && self.sema.const_eval_depth == 0
                {
                    let sub = self.sema.subst_stack.last().cloned();
                    let gid = self.sema.register_deferred_async_const(
                        None,
                        &cv,
                        ty,
                        c.init.clone(),
                        self.mod_id,
                        self.self_ty,
                        sub,
                        c.span,
                    );
                    crate::rust::sema::const_eval::ConstVal::DeferredGlobal(gid)
                } else {
                    cv
                };
                if let Some(scope) = self.local_consts.last_mut() {
                    scope.insert(c.name.clone(), (stored_cv.clone(), ty));
                }
                let prev = self.sema.modules[self.mod_id]
                    .consts
                    .insert(c.name.clone(), (stored_cv, ty));
                if let Some(restores) = self.local_const_restores.last_mut() {
                    restores.push((c.name.clone(), prev));
                }
            }
            ItemKind::Struct(s) if s.generics.is_empty() => {
                let ty_id = if let Some(&cached) = self.sema.local_item_types.get(&(
                    self.file,
                    self.self_ty,
                    self.cur_local_block_span,
                    s.span,
                    s.name.clone(),
                )) {
                    cached
                } else {
                    let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                    let mut flist = Vec::new();
                    match &s.kind {
                        StructKind::Unit => {}
                        StructKind::Tuple(tfs) => {
                            for (i, tf) in tfs.iter().enumerate() {
                                let ft =
                                    self.sema.resolve_type(&tf.ty, self.mod_id, self.self_ty)?;
                                flist.push((format!("{i}"), ft));
                            }
                        }
                        StructKind::Named(nfs) => {
                            for nf in nfs {
                                let ft =
                                    self.sema.resolve_type(&nf.ty, self.mod_id, self.self_ty)?;
                                flist.push((nf.name.clone(), ft));
                            }
                        }
                    }
                    let (fields, size, align) = self.sema.types.layout_fields(&flist, repr);
                    let tid =
                        self.sema
                            .types
                            .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                                name: s.name.clone(),
                                is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                                repr,
                                fields,
                                size,
                                align,
                            })));
                    self.sema.local_item_types.insert(
                        (
                            self.file,
                            self.self_ty,
                            self.cur_local_block_span,
                            s.span,
                            s.name.clone(),
                        ),
                        tid,
                    );
                    if let StructKind::Named(nfs) = &s.kind {
                        for nf in nfs {
                            if let Some(def) = &nf.default {
                                self.sema
                                    .struct_field_defaults
                                    .insert((tid, nf.name.clone()), (def.clone(), self.mod_id));
                            }
                        }
                    }
                    if crate::rust::sema::has_derive(&item.attrs, "PartialEq")
                        || crate::rust::sema::has_derive(&item.attrs, "Eq")
                    {
                        self.sema.derived_partial_eq.insert(tid);
                    }
                    if !item.attrs.is_empty() {
                        self.sema.synthesize_derives_for(
                            self.mod_id,
                            self.file,
                            &item.attrs,
                            &crate::rust::sema::derive::DeriveDecl::Struct(s.as_ref().clone()),
                            Some(tid),
                        );
                    }
                    tid
                };
                let prev = self.sema.modules[self.mod_id]
                    .types
                    .insert(s.name.clone(), ty_id);
                if let Some(r) = self.local_type_restores.last_mut() {
                    r.push((s.name.clone(), prev));
                }
            }
            ItemKind::Enum(e) if e.generics.is_empty() => {
                let ty_id = if let Some(&cached) = self.sema.local_item_types.get(&(
                    self.file,
                    self.self_ty,
                    self.cur_local_block_span,
                    e.span,
                    e.name.clone(),
                )) {
                    cached
                } else {
                    let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                    let mut vlist = Vec::new();
                    let disc_ty = repr
                        .int_tag
                        .map(|k| self.sema.types.int_type(k))
                        .unwrap_or(TY_ISIZE);
                    let mut next_disc: i128 = 0;
                    for v in &e.variants {
                        let disc = if let Some(de) = &v.discriminant {
                            let (cv, _) = self.sema.eval_const_expr(
                                de,
                                Some(disc_ty),
                                self.mod_id,
                                self.self_ty,
                            )?;
                            cv.as_i128().unwrap_or(next_disc)
                        } else {
                            next_disc
                        };
                        next_disc = disc.wrapping_add(1);
                        let mut vfields = Vec::new();
                        let is_tuple = matches!(v.kind, StructKind::Tuple(_));
                        match &v.kind {
                            StructKind::Unit => {}
                            StructKind::Tuple(tfs) => {
                                for (i, tf) in tfs.iter().enumerate() {
                                    let ft = self.sema.resolve_type(
                                        &tf.ty,
                                        self.mod_id,
                                        self.self_ty,
                                    )?;
                                    vfields.push((format!("{i}"), ft));
                                }
                            }
                            StructKind::Named(nfs) => {
                                for nf in nfs {
                                    let ft = self.sema.resolve_type(
                                        &nf.ty,
                                        self.mod_id,
                                        self.self_ty,
                                    )?;
                                    vfields.push((nf.name.clone(), ft));
                                }
                            }
                        }
                        vlist.push((v.name.clone(), disc, is_tuple, vfields));
                    }
                    let lay = self.sema.layout_enum(repr, &vlist);
                    let tid = self
                        .sema
                        .types
                        .push(TypeKind::Enum(alloc::rc::Rc::new(EnumType {
                            name: e.name.clone(),
                            repr,
                            tag_ty: lay.tag_ty,
                            has_payload: lay.has_payload,
                            payload_offset: lay.payload_offset,
                            variants: lay.variants,
                            size: lay.size,
                            align: lay.align,
                            niche: lay.niche,
                            is_stub: false,
                            tagless_zst: lay.tagless_zst,
                        })));
                    self.sema.local_item_types.insert(
                        (
                            self.file,
                            self.self_ty,
                            self.cur_local_block_span,
                            e.span,
                            e.name.clone(),
                        ),
                        tid,
                    );
                    if crate::rust::sema::has_derive(&item.attrs, "PartialEq")
                        || crate::rust::sema::has_derive(&item.attrs, "Eq")
                    {
                        self.sema.derived_partial_eq.insert(tid);
                    }
                    if !item.attrs.is_empty() {
                        self.sema.synthesize_derives_for(
                            self.mod_id,
                            self.file,
                            &item.attrs,
                            &crate::rust::sema::derive::DeriveDecl::Enum(e.as_ref().clone()),
                            Some(tid),
                        );
                    }
                    tid
                };
                let prev = self.sema.modules[self.mod_id]
                    .types
                    .insert(e.name.clone(), ty_id);
                if let Some(r) = self.local_type_restores.last_mut() {
                    r.push((e.name.clone(), prev));
                }
            }
            ItemKind::Union(u) if u.generics.is_empty() => {
                let ty_id = if let Some(&cached) = self.sema.local_item_types.get(&(
                    self.file,
                    self.self_ty,
                    self.cur_local_block_span,
                    u.span,
                    u.name.clone(),
                )) {
                    cached
                } else {
                    let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                    let mut flist = Vec::with_capacity(u.fields.len());
                    for nf in &u.fields {
                        let ft = self.sema.resolve_type(&nf.ty, self.mod_id, self.self_ty)?;
                        flist.push((nf.name.clone(), ft));
                    }
                    let (fields, size, align) = self.sema.types.layout_union(&flist, repr);
                    let tid = self.sema.types.push(TypeKind::Union(UnionType {
                        name: u.name.clone(),
                        repr,
                        fields,
                        size,
                        align,
                    }));
                    self.sema.local_item_types.insert(
                        (
                            self.file,
                            self.self_ty,
                            self.cur_local_block_span,
                            u.span,
                            u.name.clone(),
                        ),
                        tid,
                    );
                    if crate::rust::sema::has_derive(&item.attrs, "Clone") {
                        self.sema.synthesize_derives_for(
                            self.mod_id,
                            self.file,
                            &item.attrs,
                            &crate::rust::sema::derive::DeriveDecl::Union(u.as_ref().clone()),
                            Some(tid),
                        );
                    }
                    tid
                };
                let prev = self.sema.modules[self.mod_id]
                    .types
                    .insert(u.name.clone(), ty_id);
                if let Some(r) = self.local_type_restores.last_mut() {
                    r.push((u.name.clone(), prev));
                }
            }
            ItemKind::Struct(s) if !s.generics.is_empty() => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                let key = (
                    self.file,
                    self.mod_id,
                    self.cur_local_block_span,
                    s.span,
                    s.name.clone(),
                    s.generics.len(),
                );
                let gid = if let Some(&cached) = self.sema.local_generic_types.get(&key) {
                    cached
                } else {
                    let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                    let g = GenericTypeId(self.sema.generic_types.len() as u32);
                    self.sema.generic_types.push(alloc::rc::Rc::new(
                        crate::rust::sema::generics::GenericTypeTemplate {
                            mod_id: self.mod_id,
                            name: s.name.clone(),
                            generics: s.generics.clone(),
                            repr,
                            kind: GenericTypeKind::Struct(s.as_ref().clone()),
                        },
                    ));
                    self.sema.local_generic_types.insert(key, g);
                    if !item.attrs.is_empty() {
                        self.sema.synthesize_derives_for(
                            self.mod_id,
                            self.file,
                            &item.attrs,
                            &crate::rust::sema::derive::DeriveDecl::Struct(s.as_ref().clone()),
                            None,
                        );
                    }
                    g
                };
                self.sema.modules[self.mod_id].types.remove(&s.name);
                self.sema.modules[self.mod_id]
                    .generic_types
                    .insert(s.name.clone(), gid);
            }
            ItemKind::Union(u) if !u.generics.is_empty() => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                let key = (
                    self.file,
                    self.mod_id,
                    self.cur_local_block_span,
                    u.span,
                    u.name.clone(),
                    u.generics.len(),
                );
                let gid = if let Some(&cached) = self.sema.local_generic_types.get(&key) {
                    cached
                } else {
                    let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                    let g = GenericTypeId(self.sema.generic_types.len() as u32);
                    self.sema.generic_types.push(alloc::rc::Rc::new(
                        crate::rust::sema::generics::GenericTypeTemplate {
                            mod_id: self.mod_id,
                            name: u.name.clone(),
                            generics: u.generics.clone(),
                            repr,
                            kind: GenericTypeKind::Union(u.as_ref().clone()),
                        },
                    ));
                    self.sema.local_generic_types.insert(key, g);
                    if crate::rust::sema::has_derive(&item.attrs, "Clone") {
                        self.sema.synthesize_derives_for(
                            self.mod_id,
                            self.file,
                            &item.attrs,
                            &crate::rust::sema::derive::DeriveDecl::Union(u.as_ref().clone()),
                            None,
                        );
                    }
                    g
                };
                self.sema.modules[self.mod_id].types.remove(&u.name);
                self.sema.modules[self.mod_id]
                    .generic_types
                    .insert(u.name.clone(), gid);
            }
            ItemKind::Enum(e) if !e.generics.is_empty() => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                let key = (
                    self.file,
                    self.mod_id,
                    self.cur_local_block_span,
                    e.span,
                    e.name.clone(),
                    e.generics.len(),
                );
                let gid = if let Some(&cached) = self.sema.local_generic_types.get(&key) {
                    cached
                } else {
                    let repr = crate::rust::sema::parse_repr_attrs(&item.attrs);
                    let g = GenericTypeId(self.sema.generic_types.len() as u32);
                    self.sema.generic_types.push(alloc::rc::Rc::new(
                        crate::rust::sema::generics::GenericTypeTemplate {
                            mod_id: self.mod_id,
                            name: e.name.clone(),
                            generics: e.generics.clone(),
                            repr,
                            kind: GenericTypeKind::Enum(e.as_ref().clone()),
                        },
                    ));
                    self.sema.local_generic_types.insert(key, g);
                    if !item.attrs.is_empty() {
                        self.sema.synthesize_derives_for(
                            self.mod_id,
                            self.file,
                            &item.attrs,
                            &crate::rust::sema::derive::DeriveDecl::Enum(e.as_ref().clone()),
                            None,
                        );
                    }
                    g
                };
                self.sema.modules[self.mod_id].types.remove(&e.name);
                self.sema.modules[self.mod_id]
                    .generic_types
                    .insert(e.name.clone(), gid);
            }
            ItemKind::TypeAlias(__ta)
                if let TypeAliasDecl { name, generics, ty } = __ta.as_ref()
                    && !generics.is_empty() =>
            {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                let key = (
                    self.file,
                    self.mod_id,
                    self.cur_local_block_span,
                    item.span,
                    name.clone(),
                    generics.len(),
                );
                let gid = if let Some(&cached) = self.sema.local_generic_types.get(&key) {
                    cached
                } else {
                    let g = GenericTypeId(self.sema.generic_types.len() as u32);
                    self.sema.generic_types.push(alloc::rc::Rc::new(
                        crate::rust::sema::generics::GenericTypeTemplate {
                            mod_id: self.mod_id,
                            name: name.clone(),
                            generics: generics.clone(),
                            repr: Repr::default(),
                            kind: GenericTypeKind::Alias(ty.clone()),
                        },
                    ));
                    self.sema.local_generic_types.insert(key, g);
                    g
                };
                self.sema.modules[self.mod_id].types.remove(name);
                self.sema.modules[self.mod_id]
                    .generic_types
                    .insert(name.clone(), gid);
            }
            ItemKind::TypeAlias(__ta)
                if let TypeAliasDecl { name, generics, ty } = __ta.as_ref()
                    && generics.is_empty() =>
            {
                let tid = self.sema.resolve_type(ty, self.mod_id, self.self_ty)?;
                let prev = self.sema.modules[self.mod_id]
                    .types
                    .insert(name.clone(), tid);
                if let Some(r) = self.local_type_restores.last_mut() {
                    r.push((name.clone(), prev));
                }
            }
            ItemKind::Impl(imp) if imp.trait_path.is_none() && !imp.generics.is_empty() => {
                if self.sema.local_impl_spans.insert((
                    self.file,
                    self.self_ty,
                    self.cur_local_block_span,
                    imp.span,
                    local_impl_dedup_key(imp),
                )) {
                    self.sema.generic_impls.push(
                        crate::rust::sema::generics::GenericImplTemplate {
                            mod_id: self.mod_id,
                            file: self.file,
                            block: alloc::rc::Rc::new(imp.as_ref().clone()),
                        },
                    );
                }
            }
            ItemKind::Impl(imp) if imp.trait_path.is_none() && imp.generics.is_empty() => {
                let target_ty = self
                    .sema
                    .resolve_type(&imp.target, self.mod_id, self.self_ty)?;
                let mut has_generic_fn = false;
                for sub in &imp.items {
                    match &sub.kind {
                        ItemKind::Fn(f) if f.generics.is_empty() => {
                            let fid = self.sema.register_local_fn(
                                self.mod_id,
                                self.file,
                                Some(target_ty),
                                f,
                                &sub.attrs,
                            )?;
                            self.sema
                                .insert_inherent_method(target_ty, f.name.clone(), fid);
                        }
                        ItemKind::Fn(_) => {
                            has_generic_fn = true;
                        }
                        ItemKind::Const(_) => {}
                        _ => {}
                    }
                }
                if has_generic_fn
                    && self.sema.local_impl_spans.insert((
                        self.file,
                        self.self_ty,
                        self.cur_local_block_span,
                        imp.span,
                        local_impl_dedup_key(imp),
                    ))
                {
                    self.sema.generic_impls.push(
                        crate::rust::sema::generics::GenericImplTemplate {
                            mod_id: self.mod_id,
                            file: self.file,
                            block: alloc::rc::Rc::new(imp.as_ref().clone()),
                        },
                    );
                }
            }
            ItemKind::Trait(t) => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                let key = (self.file, t.span, t.name.clone());
                let tid = if let Some(&cached) = self.sema.local_traits.get(&key) {
                    cached
                } else {
                    let id = TraitId(self.sema.traits.len() as u32);
                    self.sema
                        .traits
                        .push(crate::rust::sema::generics::TraitTemplate {
                            mod_id: self.mod_id,
                            file: self.file,
                            decl: alloc::rc::Rc::new(t.as_ref().clone()),
                        });
                    self.sema.local_traits.insert(key, id);
                    id
                };
                self.sema.modules[self.mod_id]
                    .traits
                    .insert(t.name.clone(), tid);
                self.sema.invalidate_mod_in_scope_traits(self.mod_id);
            }
            ItemKind::Impl(imp) if imp.trait_path.is_some() => {
                if imp.is_negative {
                    return Ok(());
                }
                let tpath = &imp.trait_path.as_ref().unwrap().0;
                let trait_id = self.sema.resolve_trait_path(tpath, self.mod_id);
                let resolved_target = if imp.generics.is_empty() {
                    self.sema
                        .resolve_type(&imp.target, self.mod_id, self.self_ty)
                        .ok()
                } else {
                    None
                };
                if self.sema.local_impl_spans.insert((
                    self.file,
                    self.self_ty,
                    self.cur_local_block_span,
                    imp.span,
                    local_impl_dedup_key(imp),
                )) || resolved_target.is_some_and(|tty| {
                    !self.sema.trait_impls.iter().any(|existing| {
                        existing.trait_id == trait_id && existing.resolved_target == Some(tty)
                    })
                }) {
                    self.sema
                        .trait_impls
                        .push(crate::rust::sema::generics::TraitImplTemplate {
                            mod_id: self.mod_id,
                            file: self.file,
                            trait_id,
                            resolved_target,
                            block: alloc::rc::Rc::new(imp.as_ref().clone()),
                        });
                }
                if let Some(target_ty) = resolved_target
                    && imp.trait_path.as_ref().is_none_or(|(_, ta)| ta.is_empty())
                {
                    for sub in &imp.items {
                        if let ItemKind::Fn(f) = &sub.kind
                            && f.generics.is_empty()
                        {
                            let fid = self.sema.register_local_fn(
                                self.mod_id,
                                self.file,
                                Some(target_ty),
                                f,
                                &sub.attrs,
                            )?;
                            if let Some(tid) = trait_id {
                                self.sema
                                    .local_trait_impl_methods
                                    .insert((target_ty, tid, f.name.clone()), fid);
                                self.sema.needs_drop_cache.clear();
                            }
                            self.sema.insert_inherent_method_if_vacant(
                                target_ty,
                                f.name.clone(),
                                fid,
                            );
                        }
                    }
                }
            }
            ItemKind::Static(s) => {
                let ty = self.sema.resolve_type(&s.ty, self.mod_id, self.self_ty)?;
                let gid = GlobalId(self.sema.globals.len() as u32);
                let link_name = format!("__rs_lstatic_{}_{}", gid.0, s.name);
                let init = if let Some(init_expr) = &s.init {
                    let (cv, _) = self.sema.eval_const_expr(
                        init_expr,
                        Some(ty),
                        self.mod_id,
                        self.self_ty,
                    )?;
                    self.sema.static_vals.insert(gid, cv.clone());
                    let sz = self.sema.types.size_of(ty) as usize;
                    let mut bytes = vec![0u8; sz];
                    let mut relocs = Vec::new();
                    cv.encode(&self.sema.types, ty, 0, &mut bytes, &mut relocs);
                    if bytes.iter().all(|&b| b == 0) && relocs.is_empty() {
                        HirGlobalInit::Zero
                    } else {
                        HirGlobalInit::Bytes { bytes, relocs }
                    }
                } else {
                    HirGlobalInit::Zero
                };
                self.sema.globals.push(HirGlobal {
                    id: gid,
                    name: s.name.clone(),
                    link_name,
                    ty,
                    is_mut: s.is_mut,
                    is_extern: s.init.is_none(),
                    is_exported: false,
                    is_thread_local: crate::rust::sema::resolve::has_attr(
                        &item.attrs,
                        "thread_local",
                    ),
                    is_used: crate::rust::sema::resolve::has_attr(&item.attrs, "used"),
                    link_section: crate::rust::sema::resolve::attr_str(&item.attrs, "link_section")
                        .map(crate::rust::sema::resolve::normalize_link_section),
                    init,
                    file: self.file,
                    span: s.span,
                });
                let prev = self.sema.modules[self.mod_id]
                    .statics
                    .insert(s.name.clone(), (gid, ty));
                if let Some(r) = self.local_static_restores.last_mut() {
                    r.push((s.name.clone(), prev));
                }
            }
            ItemKind::Fn(f) if f.generics.is_empty() => {
                let fid =
                    self.sema
                        .register_local_fn(self.mod_id, self.file, None, f, &item.attrs)?;
                let prev = self.sema.modules[self.mod_id]
                    .fns
                    .insert(f.name.clone(), fid);
                if let Some(r) = self.local_fn_restores.last_mut() {
                    r.push((f.name.clone(), prev));
                }
            }
            ItemKind::Fn(f) if !f.generics.is_empty() => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                let gid = GenericFnId(self.sema.generic_fns.len() as u32);
                self.sema
                    .generic_fns
                    .push(crate::rust::sema::generics::GenericFnTemplate {
                        mod_id: self.mod_id,
                        file: self.file,
                        name: f.name.clone(),
                        decl: f.as_ref().clone(),
                        attrs: item.attrs.clone(),
                    });
                self.sema.modules[self.mod_id]
                    .generic_fns
                    .insert(f.name.clone(), gid);
            }
            ItemKind::Mod(__md)
                if let ModDecl {
                    name,
                    items: Some(inner),
                } = __md.as_ref() =>
            {
                let sub_id =
                    self.sema
                        .populate_inline_local_mod(self.mod_id, self.file, name, inner)?;
                let prev = self.sema.modules[self.mod_id]
                    .submodules
                    .insert(name.clone(), sub_id);
                if let Some(r) = self.local_submod_restores.last_mut() {
                    r.push((name.clone(), prev));
                }
            }
            ItemKind::Mod(__md) if let ModDecl { name, items: None } = __md.as_ref() => {
                let path_attr = item.attrs.iter().find_map(|a| {
                    if a.path.len() == 1
                        && a.path[0] == "path"
                        && let AttrArgs::EqStr(s) = &a.args
                    {
                        Some(s.clone())
                    } else {
                        None
                    }
                });
                let found_cfid = path_attr
                    .as_deref()
                    .and_then(|ep| {
                        self.sema
                            .config
                            .child_files
                            .get(&(self.file, format!("{name}#path={ep}")))
                    })
                    .or_else(|| self.sema.config.child_files.get(&(self.file, name.clone())))
                    .copied();
                if let Some(cfid) = found_cfid {
                    let child_items = self.sema.files[cfid.0 as usize].ast.items.clone();
                    let sub_id = self.sema.populate_inline_local_mod(
                        self.mod_id,
                        cfid,
                        name,
                        &child_items,
                    )?;
                    let prev = self.sema.modules[self.mod_id]
                        .submodules
                        .insert(name.clone(), sub_id);
                    if let Some(r) = self.local_submod_restores.last_mut() {
                        r.push((name.clone(), prev));
                    }
                }
            }
            ItemKind::Use(tree) => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                self.sema.apply_use_tree(self.mod_id, &[], tree);
            }
            ItemKind::ExternCrate(__ec) => {
                let ExternCrateDecl { name, alias } = __ec.as_ref();
                let bind = alias.as_deref().unwrap_or(name.as_str());
                if bind != "_" {
                    let target = if name == "self" {
                        Some(self.sema.modules[self.mod_id].crate_root)
                    } else if (name == "core" || name == "alloc" || name == "std")
                        && self.sema.resolve_extern_crate(self.mod_id, name).is_none()
                    {
                        self.sema.core_mod_id
                    } else {
                        self.sema.resolve_extern_crate(self.mod_id, name)
                    };
                    if let Some(target_mod) = target {
                        let prev = self.sema.modules[self.mod_id]
                            .submodules
                            .insert(alloc::string::String::from(bind), target_mod);
                        if let Some(r) = self.local_submod_restores.last_mut() {
                            r.push((alloc::string::String::from(bind), prev));
                        }
                    }
                }
            }
            ItemKind::ExternBlock(eb) => {
                if let Some(slot) = self.local_mod_restores.last_mut()
                    && slot.is_none()
                {
                    *slot = Some(self.sema.modules[self.mod_id].clone());
                }
                for pair in crate::rust::sema::resolve::extract_link_attrs(&item.attrs) {
                    if !self.sema.native_links.contains(&pair) {
                        self.sema.native_links.push(pair);
                    }
                }
                for eitem in &eb.items {
                    for pair in crate::rust::sema::resolve::extract_link_attrs(&eitem.attrs) {
                        if !self.sema.native_links.contains(&pair) {
                            self.sema.native_links.push(pair);
                        }
                    }
                    match &eitem.kind {
                        ItemKind::Fn(ef) => {
                            let link_name =
                                crate::rust::sema::resolve::attr_str(&eitem.attrs, "link_name")
                                    .map(crate::rust::sema::resolve::normalize_extern_link_name)
                                    .unwrap_or_else(|| ef.name.clone());
                            let (link_lib, link_kind) =
                                match crate::rust::sema::resolve::extract_link_lib_and_kind(
                                    &item.attrs,
                                )
                                .or_else(|| {
                                    crate::rust::sema::resolve::extract_link_lib_and_kind(
                                        &eitem.attrs,
                                    )
                                }) {
                                    Some((n, k)) => (Some(n), k),
                                    None => (None, None),
                                };
                            let mut params = Vec::with_capacity(ef.params.len());
                            for p in &ef.params {
                                if let FnParam::Typed { ty, .. } = p {
                                    params.push(self.sema.resolve_type(
                                        ty,
                                        self.mod_id,
                                        self.self_ty,
                                    )?);
                                }
                            }
                            let ret = match &ef.ret {
                                Some(rt) => {
                                    self.sema.resolve_type(rt, self.mod_id, self.self_ty)?
                                }
                                None => TY_UNIT,
                            };
                            let eid = ExternFnId(self.sema.extern_fns.len() as u32);
                            self.sema.extern_fns.push(crate::rust::sema::ExternFnSig {
                                id: eid,
                                name: ef.name.clone(),
                                link_name,
                                params,
                                ret,
                                is_variadic: ef.is_variadic,
                                link_lib,
                                link_kind,
                            });
                            self.sema.modules[self.mod_id]
                                .extern_fns
                                .insert(ef.name.clone(), eid);
                            self.sema.modules[self.mod_id].fns.remove(&ef.name);
                            self.sema.modules[self.mod_id].generic_fns.remove(&ef.name);
                        }
                        ItemKind::Static(es) => {
                            let ty = self.sema.resolve_type(&es.ty, self.mod_id, self.self_ty)?;
                            let link_name =
                                crate::rust::sema::resolve::attr_str(&eitem.attrs, "link_name")
                                    .map(crate::rust::sema::resolve::normalize_extern_link_name)
                                    .unwrap_or_else(|| es.name.clone());
                            let gid = GlobalId(self.sema.globals.len() as u32);
                            self.sema.globals.push(HirGlobal {
                                id: gid,
                                name: es.name.clone(),
                                link_name,
                                ty,
                                is_mut: es.is_mut,
                                is_extern: true,
                                is_exported: false,
                                is_thread_local: crate::rust::sema::resolve::has_attr(
                                    &eitem.attrs,
                                    "thread_local",
                                ),
                                is_used: crate::rust::sema::resolve::has_attr(&eitem.attrs, "used"),
                                link_section: crate::rust::sema::resolve::attr_str(
                                    &eitem.attrs,
                                    "link_section",
                                )
                                .map(crate::rust::sema::resolve::normalize_link_section),
                                init: HirGlobalInit::Zero,
                                file: self.file,
                                span: es.span,
                            });
                            self.sema.modules[self.mod_id]
                                .statics
                                .insert(es.name.clone(), (gid, ty));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn local_impl_dedup_key(imp: &ImplBlock) -> String {
    let trait_key = imp
        .trait_path
        .as_ref()
        .map_or_else(String::new, |(p, _)| p.join("::"));
    format!("{trait_key}=>{:?}", imp.target.kind)
}
