//! Trait-method dispatch and coercion unification for `LocalConstraintSolver`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::{ImplTargetHead, Sema, TraitId};
use super::solve_expr::{ExprKey, LocalConstraintSolver, SelfMatchMode, self_param_ok};
use super::traits::{ImplMatch, Obligation};
use super::{InferArg, InferCx, InferSubst, InferTy, InferTyId};

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_generic_trait_method(
        &mut self,
        cand: InferTyId,
        method: &str,
        method_ty_args: &[GenericArg],
        args: &'a [Expr],
        env: &BTreeMap<String, InferTyId>,
        call_key: ExprKey,
        call_span: Span,
        mode: SelfMatchMode,
        scope_filter: Option<&[TraitId]>,
    ) -> Option<InferTyId> {
        let cand_var_kind = match self.cx.node(self.cx.resolve_shallow(cand)) {
            InferTy::Var(vid) => Some(self.cx.var_kind(*vid)),
            _ => None,
        };
        let cand_is_general_var = matches!(
            cand_var_kind,
            Some(super::VarKind::General | super::VarKind::MaybeUnsized)
        );
        self.bc.sema.sync_trait_impl_index();
        let mut search_groups: Vec<Vec<usize>> = Vec::new();
        if let Some(allowed) = scope_filter {
            // An open type matches only impls for any type, as it can also be a reference.
            let heads = self.cx.target_heads(self.bc.sema, cand).unwrap_or_default();
            let mut specific: Vec<usize> = Vec::new();
            let mut blanket: Vec<usize> = Vec::new();
            for &tid in allowed {
                let unresolved = (!heads.is_empty()).then_some(ImplTargetHead::Unresolved);
                for head in heads.iter().copied().chain(unresolved) {
                    let by_head = &self.bc.sema.trait_impls_by_trait_head;
                    for &idx in by_head.get(&(tid, head)).into_iter().flatten() {
                        if !specific.contains(&idx) {
                            specific.push(idx);
                        }
                    }
                }
                if let Some(b) = self
                    .bc
                    .sema
                    .trait_impls_by_trait_head
                    .get(&(tid, ImplTargetHead::Blanket))
                {
                    // On an unconstrained general type variable `?T`, a blanket impl
                    // is only sound to select if the trait has no competing non-blanket
                    // impls (e.g. `Into`/`StreamExt` are blanket-only, whereas `ToOwned`
                    // and `Borrow` also have specific impls like `str`/`String`).
                    let has_specific = cand_is_general_var
                        && self
                            .bc
                            .sema
                            .trait_impls_by_trait
                            .get(&tid)
                            .is_some_and(|all| all.len() > b.len());
                    if !has_specific {
                        blanket.extend_from_slice(b);
                    }
                }
            }
            if !specific.is_empty() {
                search_groups.push(specific);
            }
            if !blanket.is_empty() {
                search_groups.push(blanket);
            }
        } else {
            let (b0, b1, blanket) = self.bc.sema.trait_impl_method_index.get(method)?.clone();
            if !cand_is_general_var {
                let mut specific: Vec<usize> = b0;
                specific.extend(b1);
                if !specific.is_empty() {
                    search_groups.push(specific);
                }
            }
            if !blanket.is_empty() {
                search_groups.push(blanket);
            }
        }
        let max_matches = if args.is_empty() { 1 } else { 8 };
        for group in search_groups {
            let mut matching: Vec<(usize, FnDecl, usize)> = Vec::new();
            let mut common_trait_id: Option<Option<TraitId>> = None;
            let mut exceeded_limit = false;
            for ti_idx in group {
                let (imp_mod, block, fdecl, fn_mod, ti_trait_id) = {
                    let ti = &self.bc.sema.trait_impls[ti_idx];
                    if let Some(allowed) = scope_filter
                        && ti.trait_id.is_none_or(|tid| !allowed.contains(&tid))
                    {
                        continue;
                    }
                    let Some((fdecl, _, fn_mod, _)) =
                        self.bc.sema.lookup_trait_impl_or_default_method(ti, method)
                    else {
                        continue;
                    };
                    (
                        ti.mod_id,
                        alloc::rc::Rc::clone(&ti.block),
                        fdecl,
                        fn_mod,
                        ti.trait_id,
                    )
                };
                if !self_param_ok(&fdecl, mode) {
                    continue;
                }
                let typed_count = fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter(|p| matches!(p, FnParam::Typed { .. }))
                    .count();
                if typed_count != args.len() {
                    continue;
                }
                let snap = self.cx.snapshot_light();
                let subst = self.cx.instantiate_impl_generics(&block);
                let imp_self =
                    self.cx
                        .lower_type_expr(self.bc.sema, &block.target, imp_mod, None, &subst);
                let ok = self.cx.unify(self.bc.sema, imp_self, cand).is_ok() && {
                    let found = ImplMatch {
                        subst,
                        self_ty: imp_self,
                    };
                    self.cx.impl_bounds_may_hold(self.bc.sema, ti_idx, &found)
                };
                self.cx.rollback_light(snap);
                if ok {
                    common_trait_id = match common_trait_id {
                        None => Some(ti_trait_id),
                        Some(prev) if prev == ti_trait_id => Some(prev),
                        Some(_) => Some(None),
                    };
                    if matching.len() <= max_matches {
                        matching.push((ti_idx, fdecl, fn_mod));
                    } else {
                        exceeded_limit = true;
                        if matches!(common_trait_id, Some(None)) {
                            break;
                        }
                    }
                }
            }
            // When all matching impls belong to a single non-generic trait (e.g. `RangeFrom<IntVar>`
            // matching multiple specialized `Iterator` impls), dispatch through the trait's own method
            // signature with `Self = cand` and let `Obligation::Trait`/`Projection` resolve `cand`.
            if (exceeded_limit || matching.len() > 1)
                && let Some(Some(tid)) = common_trait_id
                && self.bc.sema.traits[tid.0 as usize].decl.generics.is_empty()
                && let Some((tr_mod, tr_fdecl)) = {
                    let tr = &self.bc.sema.traits[tid.0 as usize];
                    tr.decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f)
                            if f.name == method
                                && self_param_ok(f, mode)
                                && f.params
                                    .iter()
                                    .skip(1)
                                    .filter(|p| matches!(p, FnParam::Typed { .. }))
                                    .count()
                                    == args.len() =>
                        {
                            Some((tr.mod_id, f.clone()))
                        }
                        _ => None,
                    })
                }
            {
                self.cx
                    .register(Obligation::Trait(super::traits::TraitPredicate {
                        self_ty: cand,
                        trait_id: tid,
                        args: Vec::new(),
                        assoc_eqs: Vec::new(),
                    }));
                let mut subst = InferSubst {
                    self_trait_id: Some(tid),
                    ..Default::default()
                };
                self.instantiate_generics(
                    &tr_fdecl.generics,
                    method_ty_args,
                    &tr_fdecl.where_trait_bounds,
                    &mut subst,
                );
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &tr_fdecl.generics,
                    &tr_fdecl.where_trait_bounds,
                    &tr_fdecl.where_assoc_bounds,
                    tr_mod,
                    Some(cand),
                    &subst,
                );
                let typed_params: Vec<&TypeExpr> = tr_fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        FnParam::SelfParam { .. } => None,
                    })
                    .collect();
                for (arg_e, pte) in args.iter().zip(typed_params.iter()) {
                    let pt = self
                        .cx
                        .lower_type_expr(self.bc.sema, pte, tr_mod, Some(cand), &subst);
                    let at = self.lower_value_expr(arg_e, env);
                    self.unify_arg_with_param(at, pt);
                }
                self.drain_ready_closures();
                self.cx.solve_obligations(self.bc.sema);
                let ret_ty = match tr_fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, tr_mod, Some(cand), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                self.record_subst(call_key, call_span, subst);
                return Some(ret_ty);
            }
            if exceeded_limit {
                continue;
            }
            let mut prelowered_args: Option<Vec<InferTyId>> = None;
            if matching.len() > 1 && matching.len() <= 8 && !args.is_empty() {
                let lowered: Vec<InferTyId> =
                    args.iter().map(|a| self.lower_value_expr(a, env)).collect();
                self.drain_ready_closures();
                self.cx.solve_obligations(self.bc.sema);
                let mut survivors = Vec::new();
                for (ti_idx, fdecl, fn_mod) in matching {
                    let (imp_mod, block, trait_id_opt, trait_args_ast, is_default) = {
                        let ti = &self.bc.sema.trait_impls[ti_idx];
                        let is_def = !ti.block.items.iter().any(|it| {
                            matches!(&it.kind, ItemKind::Fn(f) if f.name == method && f.body.is_some())
                        });
                        let targs = ti
                            .block
                            .trait_path
                            .as_ref()
                            .map(|(_, a)| a.clone())
                            .unwrap_or_default();
                        (
                            ti.mod_id,
                            alloc::rc::Rc::clone(&ti.block),
                            ti.trait_id,
                            targs,
                            is_def,
                        )
                    };
                    let snap = self.cx.snapshot();
                    let prev_conflict = self.had_conflict;
                    let prev_dc = self.deref_checks.len();
                    let prev_obs = self.cx.obligations.len();
                    self.had_conflict = false;
                    let mut imp_subst = InferSubst::default();
                    for gp in &block.generics {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = self
                                    .cx
                                    .fresh_ty_var_for_param(tp, &block.where_trait_bounds);
                                imp_subst.types.insert(tp.name.clone(), v);
                            }
                            GenericParam::Const(cp) => {
                                imp_subst
                                    .consts
                                    .insert(cp.name.clone(), self.cx.fresh_const_var());
                            }
                        }
                    }
                    let imp_self = self.cx.lower_type_expr(
                        self.bc.sema,
                        &block.target,
                        imp_mod,
                        None,
                        &imp_subst,
                    );
                    let mut ok = self.cx.unify(self.bc.sema, imp_self, cand).is_ok();
                    if ok {
                        let mut subst = if is_default && let Some(tid) = trait_id_opt {
                            let mut ts = InferSubst::default();
                            let tgens = self.bc.sema.traits[tid.0 as usize].decl.generics.clone();
                            for (idx, gp) in tgens.iter().enumerate() {
                                match gp {
                                    GenericParam::Type(tp) => {
                                        let v = if let Some(GenericArg::Type(ate)) =
                                            trait_args_ast.get(idx)
                                        {
                                            self.cx.lower_type_expr(
                                                self.bc.sema,
                                                ate,
                                                imp_mod,
                                                Some(imp_self),
                                                &imp_subst,
                                            )
                                        } else if let Some(def_te) = &tp.default {
                                            let tr_mod = self.bc.sema.traits[tid.0 as usize].mod_id;
                                            self.cx.lower_type_expr(
                                                self.bc.sema,
                                                def_te,
                                                tr_mod,
                                                Some(imp_self),
                                                &ts,
                                            )
                                        } else {
                                            self.cx.fresh_ty_var()
                                        };
                                        ts.types.insert(tp.name.clone(), v);
                                    }
                                    GenericParam::Const(cp) => {
                                        let c = if let Some(GenericArg::Const(ace)) =
                                            trait_args_ast.get(idx)
                                        {
                                            self.cx.lower_const_expr(
                                                self.bc.sema,
                                                ace,
                                                imp_mod,
                                                &imp_subst,
                                            )
                                        } else if let Some(def_ce) = &cp.default {
                                            let tr_mod = self.bc.sema.traits[tid.0 as usize].mod_id;
                                            self.cx.lower_const_expr(
                                                self.bc.sema,
                                                def_ce,
                                                tr_mod,
                                                &ts,
                                            )
                                        } else {
                                            self.cx.fresh_const_var()
                                        };
                                        ts.consts.insert(cp.name.clone(), c);
                                    }
                                }
                            }
                            ts
                        } else {
                            imp_subst.clone()
                        };
                        self.instantiate_generics(
                            &fdecl.generics,
                            method_ty_args,
                            &fdecl.where_trait_bounds,
                            &mut subst,
                        );
                        self.cx.enqueue_generic_bounds(
                            self.bc.sema,
                            &block.generics,
                            &block.where_trait_bounds,
                            &block.where_assoc_bounds,
                            imp_mod,
                            Some(imp_self),
                            &imp_subst,
                        );
                        self.cx.enqueue_generic_bounds(
                            self.bc.sema,
                            &fdecl.generics,
                            &fdecl.where_trait_bounds,
                            &fdecl.where_assoc_bounds,
                            fn_mod,
                            Some(imp_self),
                            &subst,
                        );
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .skip(1)
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                FnParam::SelfParam { .. } => None,
                            })
                            .collect();
                        for (&at, pte) in lowered.iter().zip(typed_params.iter()) {
                            let pt = self.cx.lower_type_expr(
                                self.bc.sema,
                                pte,
                                fn_mod,
                                Some(imp_self),
                                &subst,
                            );
                            self.unify_arg_with_param(at, pt);
                        }
                        self.cx.solve_obligations(self.bc.sema);
                        ok = !self.had_conflict
                            && {
                                let found = ImplMatch {
                                    subst: imp_subst.clone(),
                                    self_ty: imp_self,
                                };
                                self.cx.impl_bounds_may_hold(self.bc.sema, ti_idx, &found)
                            }
                            && self.cx.obligations.len() <= prev_obs;
                    }
                    self.had_conflict = prev_conflict;
                    self.deref_checks.truncate(prev_dc);
                    self.cx.rollback(snap);
                    if ok {
                        survivors.push((ti_idx, fdecl, fn_mod));
                    }
                }
                matching = survivors;
                prelowered_args = Some(lowered);
            }
            if matching.len() == 1 {
                let (ti_idx, fdecl, fn_mod) = matching.pop().unwrap();
                let (imp_mod, imp_block, trait_id_opt, is_default) = {
                    let ti = &self.bc.sema.trait_impls[ti_idx];
                    let is_def = !ti.block.items.iter().any(|it| {
                        matches!(&it.kind, ItemKind::Fn(f) if f.name == method && f.body.is_some())
                    });
                    (
                        ti.mod_id,
                        alloc::rc::Rc::clone(&ti.block),
                        ti.trait_id,
                        is_def,
                    )
                };
                let trait_args_ast: &[GenericArg] = imp_block
                    .trait_path
                    .as_ref()
                    .map(|(_, a)| a.as_slice())
                    .unwrap_or(&[]);
                let mut imp_subst = InferSubst::default();
                for gp in &imp_block.generics {
                    match gp {
                        GenericParam::Type(tp) => {
                            let v = self
                                .cx
                                .fresh_ty_var_for_param(tp, &imp_block.where_trait_bounds);
                            imp_subst.types.insert(tp.name.clone(), v);
                        }
                        GenericParam::Const(cp) => {
                            imp_subst
                                .consts
                                .insert(cp.name.clone(), self.cx.fresh_const_var());
                        }
                    }
                }
                let imp_self = self.cx.lower_type_expr(
                    self.bc.sema,
                    &imp_block.target,
                    imp_mod,
                    None,
                    &imp_subst,
                );
                // Calling a method on an unconstrained general type variable `?T` must not
                // unify `?T` with a concrete impl target `Self` (because auto-deref/auto-ref
                // means `?T` could be `&Self`, `Box<Self>`, etc.); only blanket impls (where
                // `imp_self` is itself a type variable, e.g. `impl<T, U> TryInto<U> for T`)
                // preserve `?T`'s polymorphism safely.
                if cand_is_general_var
                    && !matches!(
                        self.cx.node(self.cx.resolve_shallow(imp_self)),
                        InferTy::Var(_)
                    )
                {
                    return None;
                }
                if self.cx.unify(self.bc.sema, imp_self, cand).is_err() {
                    return None;
                }
                // Default trait methods resolve their parameter/return types in the trait's
                // generic namespace (mapped from the impl's trait arguments), whereas impl
                // methods resolve them in the impl's own generic namespace.
                let mut subst = if is_default && let Some(trait_id) = trait_id_opt {
                    let mut trait_subst = InferSubst {
                        self_trait_id: Some(trait_id),
                        ..Default::default()
                    };
                    let tdecl_generics = self.bc.sema.traits[trait_id.0 as usize]
                        .decl
                        .generics
                        .clone();
                    for (idx, gp) in tdecl_generics.iter().enumerate() {
                        match gp {
                            GenericParam::Type(tp) => {
                                let v = if let Some(GenericArg::Type(ate)) = trait_args_ast.get(idx)
                                {
                                    self.cx.lower_type_expr(
                                        self.bc.sema,
                                        ate,
                                        imp_mod,
                                        Some(imp_self),
                                        &imp_subst,
                                    )
                                } else if let Some(def_te) = &tp.default {
                                    let tr_mod = self.bc.sema.traits[trait_id.0 as usize].mod_id;
                                    self.cx.lower_type_expr(
                                        self.bc.sema,
                                        def_te,
                                        tr_mod,
                                        Some(imp_self),
                                        &trait_subst,
                                    )
                                } else {
                                    self.cx.fresh_ty_var()
                                };
                                trait_subst.types.insert(tp.name.clone(), v);
                                trait_subst.self_trait_args.push(InferArg::Type(v));
                            }
                            GenericParam::Const(cp) => {
                                let c = if let Some(GenericArg::Const(ace)) =
                                    trait_args_ast.get(idx)
                                {
                                    self.cx
                                        .lower_const_expr(self.bc.sema, ace, imp_mod, &imp_subst)
                                } else if let Some(def_ce) = &cp.default {
                                    let tr_mod = self.bc.sema.traits[trait_id.0 as usize].mod_id;
                                    self.cx.lower_const_expr(
                                        self.bc.sema,
                                        def_ce,
                                        tr_mod,
                                        &trait_subst,
                                    )
                                } else {
                                    self.cx.fresh_const_var()
                                };
                                trait_subst.consts.insert(cp.name.clone(), c);
                                trait_subst.self_trait_args.push(InferArg::Const(c));
                            }
                        }
                    }
                    trait_subst
                } else {
                    let mut s = imp_subst.clone();
                    s.self_trait_id = trait_id_opt;
                    if trait_id_opt.is_some() {
                        for ga in trait_args_ast {
                            match ga {
                                GenericArg::Type(ate) => {
                                    let v = self.cx.lower_type_expr(
                                        self.bc.sema,
                                        ate,
                                        imp_mod,
                                        Some(imp_self),
                                        &imp_subst,
                                    );
                                    s.self_trait_args.push(InferArg::Type(v));
                                }
                                GenericArg::Const(ace) => {
                                    let c = self.cx.lower_const_expr(
                                        self.bc.sema,
                                        ace,
                                        imp_mod,
                                        &imp_subst,
                                    );
                                    s.self_trait_args.push(InferArg::Const(c));
                                }
                            }
                        }
                    }
                    s
                };
                self.instantiate_generics(
                    &fdecl.generics,
                    method_ty_args,
                    &fdecl.where_trait_bounds,
                    &mut subst,
                );
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &imp_block.generics,
                    &imp_block.where_trait_bounds,
                    &imp_block.where_assoc_bounds,
                    imp_mod,
                    Some(imp_self),
                    &imp_subst,
                );
                self.cx.enqueue_generic_bounds(
                    self.bc.sema,
                    &fdecl.generics,
                    &fdecl.where_trait_bounds,
                    &fdecl.where_assoc_bounds,
                    fn_mod,
                    Some(imp_self),
                    &subst,
                );
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .skip(1)
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        FnParam::SelfParam { .. } => None,
                    })
                    .collect();
                for (idx, (arg_e, pte)) in args.iter().zip(typed_params.iter()).enumerate() {
                    let pt =
                        self.cx
                            .lower_type_expr(self.bc.sema, pte, fn_mod, Some(imp_self), &subst);
                    let at = prelowered_args
                        .as_ref()
                        .and_then(|v| v.get(idx).copied())
                        .unwrap_or_else(|| self.lower_value_expr(arg_e, env));
                    self.unify_arg_with_param(at, pt);
                }
                let ret = match fdecl.ret.as_ref() {
                    Some(rte) => {
                        self.cx
                            .lower_type_expr(self.bc.sema, rte, fn_mod, Some(imp_self), &subst)
                    }
                    None => self.cx.concrete(TY_UNIT),
                };
                let mut merged = imp_subst;
                for (k, v) in subst.types {
                    merged.types.insert(k, v);
                }
                for (k, c) in subst.consts {
                    merged.consts.insert(k, c);
                }
                self.record_subst(call_key, call_span, merged);
                return Some(ret);
            }
            if matching.len() > 1 {
                if matches!(self.cx.node(cand), InferTy::Var(_)) {
                    let unique_tid = {
                        let first_tid = self.bc.sema.trait_impls[matching[0].0].trait_id;
                        if let Some(tid) = first_tid
                            && matching.iter().all(|(idx, _, _)| {
                                self.bc.sema.trait_impls[*idx].trait_id == Some(tid)
                            })
                            && self.bc.sema.traits[tid.0 as usize].decl.generics.is_empty()
                            && scope_filter.is_some_and(|allowed| {
                                allowed
                                    .iter()
                                    .filter(|&&otid| {
                                        self.bc.sema.traits[otid.0 as usize].decl.items.iter().any(
                                            |it| match it {
                                                TraitItem::Fn(fd) if fd.name == method => {
                                                    self_param_ok(fd, mode)
                                                        && fd
                                                            .params
                                                            .iter()
                                                            .skip(1)
                                                            .filter(|p| {
                                                                matches!(p, FnParam::Typed { .. })
                                                            })
                                                            .count()
                                                            == args.len()
                                                }
                                                _ => false,
                                            },
                                        )
                                    })
                                    .count()
                                    == 1
                            })
                        {
                            Some(tid)
                        } else {
                            None
                        }
                    };
                    if let Some(tid) = unique_tid {
                        let (tr_mod, t_fdecl) = {
                            let tr = &self.bc.sema.traits[tid.0 as usize];
                            let fd = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Fn(fd) if fd.name == method => Some(fd.clone()),
                                _ => None,
                            });
                            (tr.mod_id, fd)
                        };
                        if let Some(t_fdecl) = t_fdecl {
                            let mut subst = InferSubst {
                                self_trait_id: Some(tid),
                                ..Default::default()
                            };
                            self.instantiate_generics(
                                &t_fdecl.generics,
                                method_ty_args,
                                &t_fdecl.where_trait_bounds,
                                &mut subst,
                            );
                            self.cx
                                .register(Obligation::Trait(super::traits::TraitPredicate {
                                    self_ty: cand,
                                    trait_id: tid,
                                    args: Vec::new(),
                                    assoc_eqs: Vec::new(),
                                }));
                            self.cx.enqueue_generic_bounds(
                                self.bc.sema,
                                &t_fdecl.generics,
                                &t_fdecl.where_trait_bounds,
                                &t_fdecl.where_assoc_bounds,
                                tr_mod,
                                Some(cand),
                                &subst,
                            );
                            let typed_params: Vec<&TypeExpr> = t_fdecl
                                .params
                                .iter()
                                .skip(1)
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    FnParam::SelfParam { .. } => None,
                                })
                                .collect();
                            for (idx, (arg_e, pte)) in
                                args.iter().zip(typed_params.iter()).enumerate()
                            {
                                let pt = self.cx.lower_type_expr(
                                    self.bc.sema,
                                    pte,
                                    tr_mod,
                                    Some(cand),
                                    &subst,
                                );
                                let at = prelowered_args
                                    .as_ref()
                                    .and_then(|v| v.get(idx).copied())
                                    .unwrap_or_else(|| self.lower_value_expr(arg_e, env));
                                self.unify_arg_with_param(at, pt);
                            }
                            let ret = match t_fdecl.ret.as_ref() {
                                Some(rte) => self.cx.lower_type_expr(
                                    self.bc.sema,
                                    rte,
                                    tr_mod,
                                    Some(cand),
                                    &subst,
                                ),
                                None => self.cx.concrete(TY_UNIT),
                            };
                            self.record_subst(call_key, call_span, subst);
                            return Some(ret);
                        }
                    }
                    continue;
                }
                return None;
            }
        }
        None
    }

    pub(super) fn unify_arg_with_param(&mut self, arg_ty: InferTyId, param_ty: InferTyId) {
        let a = self.cx.resolve_shallow(arg_ty);
        if matches!(self.cx.node(a), InferTy::Concrete(ct) if *ct == TY_NEVER) {
            return;
        }
        let p = self.cx.resolve_shallow(param_ty);
        if let InferTy::Opaque {
            bounds,
            fn_sig,
            underlying: None,
        } = self.cx.node(p).clone()
        {
            self.constrain_by_opaque(a, &bounds, fn_sig.as_ref());
            return;
        }
        // Unwrap `Pin<P>` on both sides so smart-pointer / reference unsizing coercions
        // (e.g. `Pin<Box<Empty<T>>>` -> `Pin<Box<dyn Stream<Item = U>>>`) apply uniformly.
        let peel_pin = |cx: &mut InferCx, sema: &Sema, id: InferTyId| -> Option<InferTyId> {
            let pin_gid = sema.core_pin_gid()?;
            match cx.node(id).clone() {
                InferTy::Adt { gid, args } if sema.unwrap_generic_type_alias(gid) == pin_gid => {
                    match args.first().copied() {
                        Some(InferArg::Type(inner)) => Some(cx.resolve_shallow(inner)),
                        _ => None,
                    }
                }
                InferTy::Concrete(ct) => sema.mono_type_origin.get(&ct).and_then(|(og, ma)| {
                    if sema.unwrap_generic_type_alias(*og) == pin_gid
                        && let Some(crate::rust::sema::MonoArg::Type(inner)) = ma.first()
                    {
                        Some(cx.concrete(*inner))
                    } else {
                        None
                    }
                }),
                _ => None,
            }
        };
        if let (Some(a_pin), Some(p_pin)) = (
            peel_pin(&mut self.cx, self.bc.sema, a),
            peel_pin(&mut self.cx, self.bc.sema, p),
        ) {
            self.unify_arg_with_param(a_pin, p_pin);
            return;
        }
        // Smart-pointer unsizing coercion: `Box<T>` / `Arc<T>` / `Rc<T>` -> `Box<dyn Trait>` etc.
        if let InferTy::Concrete(pct) = *self.cx.node(p)
            && let Some(pinner) = self
                .bc
                .sema
                .box_inner_ty(pct)
                .or_else(|| self.bc.sema.rc_inner_ty(pct))
            && let TypeKind::DynTrait(dt) = self.bc.sema.types.get(pinner).clone()
        {
            let p_canon_gid = self
                .bc
                .sema
                .mono_type_origin
                .get(&pct)
                .map(|(g, _)| self.bc.sema.unwrap_generic_type_alias(*g));
            let ainner = match self.cx.node(a).clone() {
                InferTy::Adt { gid, args } => {
                    let canon = self.bc.sema.unwrap_generic_type_alias(gid);
                    let is_ptr =
                        Some(canon) == p_canon_gid || Some(canon) == self.bc.sema.core_box_gid();
                    if is_ptr && let Some(InferArg::Type(el)) = args.first().copied() {
                        Some(self.cx.resolve_shallow(el))
                    } else {
                        None
                    }
                }
                InferTy::Concrete(act) => self
                    .bc
                    .sema
                    .box_inner_ty(act)
                    .or_else(|| self.bc.sema.rc_inner_ty(act))
                    .map(|it| self.cx.concrete(it)),
                _ => None,
            };
            if let Some(ain) = ainner {
                if let Some((dps, dret)) = dt.fn_sig {
                    let ips: Vec<InferTyId> = dps.iter().map(|&t| self.cx.concrete(t)).collect();
                    let ir = self.cx.concrete(dret);
                    let sig = self.cx.alloc(InferTy::FnSig {
                        params: ips,
                        ret: ir,
                        ptr: None,
                    });
                    let _ = self.cx.unify(self.bc.sema, ain, sig);
                } else if dt.trait_id < self.bc.sema.traits.len() {
                    let targs: Vec<InferArg> = dt
                        .type_args
                        .iter()
                        .map(|&t| InferArg::Type(self.cx.concrete(t)))
                        .collect();
                    let aeqs: Vec<(String, InferTyId)> = dt
                        .assoc_bindings
                        .iter()
                        .map(|(n, t)| (n.clone(), self.cx.concrete(*t)))
                        .collect();
                    self.cx
                        .register(Obligation::Trait(super::traits::TraitPredicate {
                            self_ty: ain,
                            trait_id: TraitId(dt.trait_id as u32),
                            args: targs,
                            assoc_eqs: aeqs,
                        }));
                }
            }
            return;
        }
        // Unsizing and Deref coercions between reference types (both InferTy::Ref and Concrete(&T)).
        let peel_ref =
            |cx: &mut InferCx, sema: &Sema, id: InferTyId| -> Option<(bool, InferTyId)> {
                match cx.node(id).clone() {
                    InferTy::Ref { mutable, inner } => Some((mutable, cx.resolve_shallow(inner))),
                    InferTy::Concrete(ct) => match *sema.types.get(ct) {
                        TypeKind::Ref { mutable, inner } => Some((mutable, cx.concrete(inner))),
                        _ => None,
                    },
                    _ => None,
                }
            };
        if let (Some((am, ai_res)), Some((pm, pi_res))) = (
            peel_ref(&mut self.cx, self.bc.sema, a),
            peel_ref(&mut self.cx, self.bc.sema, p),
        ) && (am == pm || (am && !pm))
        {
            if let InferTy::Concrete(pct) = *self.cx.node(pi_res)
                && let TypeKind::DynTrait(dt) = self.bc.sema.types.get(pct).clone()
            {
                if let Some((dps, dret)) = dt.fn_sig {
                    let ips: Vec<InferTyId> = dps.iter().map(|&t| self.cx.concrete(t)).collect();
                    let ir = self.cx.concrete(dret);
                    let sig = self.cx.alloc(InferTy::FnSig {
                        params: ips,
                        ret: ir,
                        ptr: None,
                    });
                    let _ = self.cx.unify(self.bc.sema, ai_res, sig);
                } else if dt.trait_id < self.bc.sema.traits.len() {
                    let targs: Vec<InferArg> = dt
                        .type_args
                        .iter()
                        .map(|&t| InferArg::Type(self.cx.concrete(t)))
                        .collect();
                    let aeqs: Vec<(String, InferTyId)> = dt
                        .assoc_bindings
                        .iter()
                        .map(|(n, t)| (n.clone(), self.cx.concrete(*t)))
                        .collect();
                    self.cx
                        .register(Obligation::Trait(super::traits::TraitPredicate {
                            self_ty: ai_res,
                            trait_id: TraitId(dt.trait_id as u32),
                            args: targs,
                            assoc_eqs: aeqs,
                        }));
                }
                return;
            }
            // Do not bind a Sized type variable to an unsized target (e.g. `&V0 -> &str`
            // may be a Deref coercion from `&String`, not `V0 = str`), while allowing
            // `?Sized` generic type parameters (e.g. `Dst: ?Sized`) to bind directly.
            if let InferTy::Var(vid) = *self.cx.node(ai_res)
                && self.cx.var_kind(vid) != super::VarKind::MaybeUnsized
                && (matches!(self.cx.node(pi_res), InferTy::Slice(_))
                    || matches!(
                        self.cx.node(pi_res),
                        InferTy::Concrete(pct) if self.bc.sema.types.is_unsized(*pct)
                    ))
            {
                return;
            }
            let param_slice_elem = match self.cx.node(pi_res).clone() {
                InferTy::Slice(pe) => Some(pe),
                InferTy::Concrete(pct) => match *self.bc.sema.types.get(pct) {
                    TypeKind::Slice(pe) => Some(self.cx.concrete(pe)),
                    _ => None,
                },
                _ => None,
            };
            if let Some(pe) = param_slice_elem {
                let arg_slice_elem = match self.cx.node(ai_res).clone() {
                    InferTy::Array { elem: ae, .. } => Some(ae),
                    InferTy::Adt { gid, args }
                        if Some(self.bc.sema.unwrap_generic_type_alias(gid))
                            == self.bc.sema.core_vec_gid() =>
                    {
                        match args.first().copied() {
                            Some(InferArg::Type(ae)) => Some(ae),
                            _ => None,
                        }
                    }
                    InferTy::Concrete(act) => match *self.bc.sema.types.get(act) {
                        TypeKind::Array { elem: ae, .. } => Some(self.cx.concrete(ae)),
                        _ => self
                            .bc
                            .sema
                            .mono_type_origin
                            .get(&act)
                            .and_then(|(og, ma)| {
                                if Some(*og) == self.bc.sema.core_vec_gid()
                                    && let Some(crate::rust::sema::MonoArg::Type(ae)) = ma.first()
                                {
                                    Some(self.cx.concrete(*ae))
                                } else {
                                    None
                                }
                            }),
                    },
                    _ => None,
                };
                if let Some(ae) = arg_slice_elem {
                    if self.cx.unify(self.bc.sema, ae, pe).is_err() {
                        self.had_conflict = true;
                    }
                    return;
                }
            }
            let snap = self.cx.snapshot_light();
            if self.cx.unify(self.bc.sema, ai_res, pi_res).is_ok() {
                return;
            }
            self.cx.rollback_light(snap);
            // Multi-step concrete Deref coercion (e.g. `&NSString -> &NSObject -> &AnyObject`
            // or `&Retained<NSWindow> -> &NSWindow -> &NSResponder -> &NSObject -> &AnyObject`).
            if let (InferTy::Concrete(act), InferTy::Concrete(pct)) =
                (self.cx.node(ai_res).clone(), self.cx.node(pi_res).clone())
            {
                let mut cur = act;
                for _ in 0..6 {
                    let Some(next) = self.step_concrete_deref(cur) else {
                        break;
                    };
                    if let InferTy::Concrete(nct) = *self.cx.node(next) {
                        if nct == pct {
                            return;
                        }
                        if nct == cur {
                            break;
                        }
                        cur = nct;
                    } else {
                        break;
                    }
                }
            }
            if let Some(dtid) = self.bc.sema.core_trait_id("ops", "Deref") {
                self.cx.register(Obligation::Projection {
                    target: pi_res,
                    self_ty: ai_res,
                    trait_id: Some(dtid),
                    trait_args: Vec::new(),
                    assoc: String::from("Target"),
                });
                self.deref_checks.push((ai_res, pi_res));
                return;
            }
        }
        // Raw-pointer mutability weakening coercion (`*mut T` -> `*const T`).
        let peel_ptr =
            |cx: &mut InferCx, sema: &Sema, id: InferTyId| -> Option<(bool, InferTyId)> {
                match cx.node(id).clone() {
                    InferTy::Ptr { mutable, inner } => Some((mutable, cx.resolve_shallow(inner))),
                    InferTy::Concrete(ct) => match *sema.types.get(ct) {
                        TypeKind::Ptr { mutable, inner } => Some((mutable, cx.concrete(inner))),
                        _ => None,
                    },
                    _ => None,
                }
            };
        if let (Some((am, ai_res)), Some((pm, pi_res))) = (
            peel_ptr(&mut self.cx, self.bc.sema, a),
            peel_ptr(&mut self.cx, self.bc.sema, p),
        ) && am
            && !pm
        {
            if self.cx.unify(self.bc.sema, ai_res, pi_res).is_err() {
                self.had_conflict = true;
            }
            return;
        }
        // Coercions apply element-wise to tuple expressions (e.g. `(u64, &Vec<u8>) -> (u64, &[u8])`).
        let peel_tuple = |cx: &mut InferCx, sema: &Sema, id: InferTyId| -> Option<Vec<InferTyId>> {
            match cx.node(id).clone() {
                InferTy::Tuple(es) => Some(es),
                InferTy::Concrete(ct) => match sema.types.get(ct).clone() {
                    TypeKind::Tuple(tt) => Some(tt.elems.iter().map(|&t| cx.concrete(t)).collect()),
                    _ => None,
                },
                _ => None,
            }
        };
        if let (Some(a_elems), Some(p_elems)) = (
            peel_tuple(&mut self.cx, self.bc.sema, a),
            peel_tuple(&mut self.cx, self.bc.sema, p),
        ) && a_elems.len() == p_elems.len()
        {
            for (ae, pe) in a_elems.into_iter().zip(p_elems) {
                self.unify_arg_with_param(ae, pe);
            }
            return;
        }
        if self.cx.unify(self.bc.sema, a, p).is_err() {
            self.had_conflict = true;
        }
    }
}
