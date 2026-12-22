//! Function-body type checking, pattern resolution, control-flow desugaring
//! (`if let`, `while let`, `let ... else`, `for`), and HIR construction.

mod asm;
pub(super) mod ast_util;
mod block;
mod builtins;
mod calls;
mod coercion;
mod expr;
mod format;
mod generic_calls;
mod infer;
mod infer_scan;
mod local_items;
mod loops;
mod methods;
mod ops;
mod paths;
mod patterns;
mod structs;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::closures::CapturedEnv;
use super::const_eval::ConstVal;
use super::generics::*;
use super::{PendingFn, Sema};

pub(super) use ast_util::type_expr_has_infer;
use ast_util::{
    expr_is_closure_like, expr_needs_inference_hint, is_untyped_float_expr, is_untyped_int_expr,
    is_var_path,
};
use block::patch_provisional_either_block;
pub(super) use block::patch_provisional_either_expr;

pub(super) type LocalConstRestore = (String, Option<(ConstVal, TypeId)>);
pub(super) type LocalStaticRestore = (String, Option<(GlobalId, TypeId)>);

pub(super) struct LoopCtx {
    pub(super) label: Option<String>,
    pub(super) label_id: u32,
    pub(super) is_block: bool,
    pub(super) break_ty: Option<TypeId>,
}

#[derive(Clone, Copy)]
pub(super) enum PendingArgHint {
    Type(TypeId),
    IterItem(TypeId),
}

/// Scoped O(1) lookup table for speculative local-type hints with undo-log rollback.
#[derive(Default)]
pub(crate) struct HintEnv {
    map: hashbrown::HashMap<String, Option<TypeId>>,
    undo: Vec<(String, Option<Option<TypeId>>)>,
}

impl HintEnv {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.undo.len()
    }

    #[inline]
    pub(crate) fn push(&mut self, (name, ty): (String, Option<TypeId>)) {
        let prev = if let Some(slot) = self.map.get_mut(&name) {
            Some(core::mem::replace(slot, ty))
        } else {
            self.map.insert(name.clone(), ty);
            None
        };
        self.undo.push((name, prev));
    }

    #[inline]
    pub(crate) fn truncate(&mut self, mark: usize) {
        while self.undo.len() > mark {
            if let Some((name, prev)) = self.undo.pop() {
                match prev {
                    Some(old) => {
                        if let Some(slot) = self.map.get_mut(&name) {
                            *slot = old;
                        }
                    }
                    None => {
                        self.map.remove(&name);
                    }
                }
            }
        }
    }

    #[inline]
    pub(crate) fn get(&self, name: &str) -> Option<Option<TypeId>> {
        self.map.get(name).copied()
    }

    #[inline]
    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.map.contains_key(name)
    }

    #[inline]
    pub(crate) fn set_latest(&mut self, name: &str, ty: Option<TypeId>) {
        if let Some(slot) = self.map.get_mut(name) {
            *slot = ty;
        }
    }
}

pub(super) struct BodyChecker<'a> {
    pub(super) sema: &'a mut Sema,
    pub(super) mod_id: usize,
    pub(super) file: FileId,
    pub(super) current_fn_id: Option<FnId>,
    pub(super) self_ty: Option<TypeId>,
    pub(super) impl_trait_id: Option<TraitId>,
    pub(super) ret_ty: TypeId,
    pub(super) is_inferring_ret: bool,
    pub(super) rpit_needs_recheck: bool,
    pub(super) inferred_ret: Option<TypeId>,
    pub(super) provisional_try_ret: Option<TypeId>,
    pub(super) provisional_result_ok: Option<TypeId>,
    pub(super) provisional_result_err: Option<TypeId>,
    pub(super) provisional_either_arm: Option<(GenericTypeId, usize, TypeId)>,
    pub(super) closure_known_param_hints: Vec<Option<TypeId>>,
    pub(super) closure_local_inits: BTreeMap<String, Expr>,
    pub(super) partial_rpit_ret: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) rpit_sig: Option<RpitFnSig>,
    pub(super) rpit_iter_item: Option<TypeId>,
    pub(super) rpit_iter_wrapped: bool,
    pub(super) rpit_future_output: Option<TypeId>,
    pub(super) rpit_deref_target: Option<TypeId>,
    pub(super) arg_future_output: Option<TypeId>,
    pub(super) expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub(super) expected_rpit_assoc: Option<(String, String, TypeId)>,
    pub(super) nom_parser_ie: Option<(TypeId, TypeId)>,
    pub(super) split_tuple_try_ok: bool,
    pub(super) expected_closure_iter_item: Option<TypeId>,
    pub(super) rpit_inner_fn_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub(super) expected_closure_partial_ret: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) expected_partial_ty: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) hint_collect_container: Option<GenericTypeId>,
    pub(super) expected_iter_elem_trait_bound: Option<(TraitId, Vec<Option<TypeId>>)>,
    pub(super) pending_arg0_hint: Option<PendingArgHint>,
    pub(super) try_ok_hint: Option<TypeId>,
    pub(super) try_err_hint: Option<TypeId>,
    pub(super) try_block_label: Option<u32>,
    pub(super) outer_fn_ret_ty: Option<(bool, TypeId)>,
    pub(super) param_into_hints: BTreeMap<String, TypeId>,
    pub(super) param_trait_bound_hints: BTreeMap<String, Vec<(TraitId, Vec<TypeId>)>>,
    pub(super) type_param_trait_bounds: BTreeMap<String, Vec<TraitId>>,
    pub(super) assoc_ty_param_bounds: BTreeMap<TypeId, Vec<TraitId>>,
    pub(super) ty_trait_bound_hints: BTreeMap<TypeId, Vec<(TraitId, Vec<TypeId>)>>,
    pub(super) type_param_vars: alloc::collections::BTreeSet<String>,
    pub(super) locals: Vec<HirLocal>,
    pub(super) uninit_locals: alloc::collections::BTreeSet<LocalId>,
    pub(super) scopes: Vec<BTreeMap<String, LocalId>>,
    pub(super) local_consts: Vec<BTreeMap<String, (ConstVal, TypeId)>>,
    pub(super) local_const_restores: Vec<Vec<LocalConstRestore>>,
    pub(super) local_type_restores: Vec<Vec<(String, Option<TypeId>)>>,
    pub(super) local_fn_restores: Vec<Vec<(String, Option<FnId>)>>,
    pub(super) local_extern_fn_restores: Vec<Vec<(String, Option<ExternFnId>)>>,
    pub(super) local_static_restores: Vec<Vec<LocalStaticRestore>>,
    pub(super) local_submod_restores: Vec<Vec<(String, Option<usize>)>>,
    pub(super) local_mod_restores: Vec<Option<super::ModuleScope>>,
    pub(super) or_pat_bindings: Option<BTreeMap<String, LocalId>>,
    pub(super) loops: Vec<LoopCtx>,
    pub(super) captured_env: Option<CapturedEnv>,
    pub(super) async_ref_captures: BTreeMap<String, (LocalId, TypeId, bool)>,
    pub(super) async_field_captures: BTreeMap<(String, String), super::closures::AsyncFieldCap>,
    pub(super) in_async: bool,
    pub(super) hint_env: HintEnv,
    pub(super) hint_target_gid: Option<GenericTypeId>,
    pub(super) hint_inner_target_gid: Option<GenericTypeId>,
    pub(super) hint_target_seed_types: BTreeMap<String, TypeId>,
    pub(super) hint_ctor_chain: Vec<GenericTypeId>,
    pub(super) hint_partial_idx_ty: Option<TypeId>,
    pub(super) hint_partial_val_ty: Option<TypeId>,
    pub(super) hint_partial_array_len: Option<u64>,
    pub(super) hint_partial_tuple_slots: Vec<Option<TypeId>>,
    pub(super) hint_call_ret_tuple: Option<(usize, Vec<GenericParam>, Vec<TypeExpr>)>,
    pub(super) pending_alias_target_rhs: Option<(usize, TypeExpr, SubstEnv)>,
    pub(super) hint_option_array_len: Option<u64>,
    pub(super) hint_prefer_slice: bool,
    pub(super) hint_prefer_int: bool,
    pub(super) in_pat_hint_scan: bool,
    pub(super) ctor_hint_depth: u8,
    pub(super) closure_sig_infer_depth: u8,
    pub(super) deref_active: Vec<TypeId>,
    pub(super) deferred_empty_vecs: BTreeMap<LocalId, DeferredEmptyVec>,
    pub(super) layer_subscriber_hint: Option<TypeId>,
    pub(super) rechecking_deferred_block: bool,
    pub(super) deferred_recheck_closures: BTreeMap<DeferredClosureKey, TypeId>,
    pub(super) cur_local_block_span: Span,
    pub(super) solved_call_hints: crate::rust::sema::infer_cx::solve_expr::SolvedCallMap,
}

pub(super) type DeferredClosureKey = (FileId, Span, Vec<TypeId>, Vec<(String, TypeId)>);

pub(super) struct DeferredEmptyVec {
    pub(super) container_gid: GenericTypeId,
    pub(super) array_len: Option<u64>,
    pub(super) init_expr: Expr,
    pub(super) used_before_push: bool,
    pub(super) allow_unit_fallback: bool,
    pub(super) resolved_ty: Option<TypeId>,
    pub(super) resolved_init: Option<HirExpr>,
    pub(super) provisional_result_ok: Option<TypeId>,
}

impl Sema {
    pub(super) fn check_fn_body(&mut self, pf: PendingFn) -> Result<HirFn, RustError> {
        let sig = self.fn_sigs[pf.fn_id.0 as usize].clone();
        let body_ast = pf.decl.body.ok_or_else(|| {
            RustError::new(
                Phase::Sema,
                pf.decl.span,
                format!("function `{}` has no body", sig.name),
            )
        })?;

        let mut is_rpit = sig.is_rpit;
        let partial_rpit_ret = if is_rpit {
            pf.decl
                .ret
                .as_ref()
                .map(|r| (pf.mod_id, super::strip_impl_trait_to_infer(r), None))
        } else {
            None
        };
        let rpit_deref_target = if is_rpit
            && let Some(TypeExpr {
                kind: TypeExprKind::ImplTrait(__it),
                ..
            }) = &pf.decl.ret
            && let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref()
            && let Some((_, _, target_te)) = assoc_bounds.iter().find(|(tp, an, _)| {
                tp.last().map(String::as_str) == Some("Deref") && an == "Target"
            }) {
            if let Some(ref s) = pf.subst {
                self.push_subst(s.clone());
            }
            let res = self.resolve_type(target_te, pf.mod_id, pf.self_ty).ok();
            if pf.subst.is_some() {
                self.pop_subst();
            }
            res
        } else {
            None
        };
        let rpit_is_async_fn = is_rpit
            && matches!(
                pf.decl.ret.as_ref().map(|r| &r.kind),
                Some(TypeExprKind::ImplFn(fb)) if fb.is_async
            );
        let rpit_closure_hint = sig
            .rpit_sig
            .as_ref()
            .map(|r| {
                (
                    r.params.clone(),
                    if rpit_is_async_fn { None } else { Some(r.ret) },
                )
            })
            .or_else(|| {
                if !is_rpit {
                    return None;
                }
                let TypeExpr {
                    kind: TypeExprKind::ImplTrait(__it),
                    ..
                } = pf.decl.ret.as_ref()?
                else {
                    return None;
                };
                let ImplTraitTypeExpr {
                    bounds,
                    bound_args,
                    assoc_bounds,
                } = __it.as_ref();
                self.sync_trait_impl_index();
                if let Some(ref s) = pf.subst {
                    self.push_subst(s.clone());
                }
                let mut res_hint: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                for tpath in bounds {
                    let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) else {
                        continue;
                    };
                    let mut resolved_bargs: Vec<TypeId> = Vec::new();
                    if let Some((_, bargs)) = bound_args.iter().find(|(bp, _)| bp == tpath) {
                        for ga in bargs {
                            if let GenericArg::Type(te) = ga
                                && let Ok(ty) = self.resolve_type(te, pf.mod_id, pf.self_ty)
                            {
                                resolved_bargs.push(ty);
                            }
                        }
                    }
                    let mut resolved_assocs: Vec<(String, TypeId)> = Vec::new();
                    for (abp, aname, ate) in assoc_bounds {
                        if abp == tpath
                            && let Ok(ty) = self.resolve_type(ate, pf.mod_id, pf.self_ty)
                        {
                            resolved_assocs.push((aname.clone(), ty));
                        }
                    }
                    let idxs = self
                        .trait_impls_by_trait
                        .get(&tid)
                        .cloned()
                        .unwrap_or_default();
                    for idx in idxs {
                        let (imp_mod, imp_gens, imp_target, imp_where, imp_targs, imp_items) = {
                            let imp = &self.trait_impls[idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                                imp.block.where_trait_bounds.clone(),
                                imp.block
                                    .trait_path
                                    .as_ref()
                                    .map(|(_, a)| a.clone())
                                    .unwrap_or_default(),
                                imp.block.items.clone(),
                            )
                        };
                        let TypeExprKind::Path { segs, args } = &imp_target.kind else {
                            continue;
                        };
                        if segs.len() != 1 || !args.is_empty() {
                            continue;
                        }
                        let Some(fb) = imp_gens
                            .iter()
                            .find_map(|gp| match gp {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        fn_bound: Some(fb),
                                        ..
                                    } = __tp.as_ref()
                                        && name == &segs[0] =>
                                {
                                    Some(fb.clone())
                                }
                                _ => None,
                            })
                            .or_else(|| {
                                imp_where.iter().find_map(|(lhs, tp, ta)| {
                                    if tp.len() == 1
                                        && tp[0] == "__fn_bound"
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs: ls, args: la }
                                                if ls.len() == 1
                                                    && la.is_empty()
                                                    && ls[0] == segs[0]
                                        )
                                        && let Some(GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::ImplFn(fb),
                                            ..
                                        })) = ta.first()
                                    {
                                        Some(fb.as_ref().clone())
                                    } else {
                                        None
                                    }
                                })
                            })
                        else {
                            continue;
                        };
                        let mut inf_t = BTreeMap::new();
                        let mut inf_c = BTreeMap::new();
                        let saved_st = core::mem::take(&mut self.subst_stack);
                        if !resolved_bargs.is_empty() {
                            for (ga, &rty) in imp_targs.iter().zip(resolved_bargs.iter()) {
                                if let GenericArg::Type(ite) = ga {
                                    self.unify_type_expr(
                                        ite, rty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                                    );
                                }
                            }
                        }
                        if !resolved_assocs.is_empty() {
                            for (aname, aty) in &resolved_assocs {
                                if let Some(ite) = imp_items.iter().find_map(|it| match &it.kind {
                                    ItemKind::TypeAlias(__ta)
                                        if let TypeAliasDecl { name, ty, .. } = __ta.as_ref()
                                            && name == aname =>
                                    {
                                        Some(ty)
                                    }
                                    _ => None,
                                }) {
                                    self.unify_type_expr(
                                        ite, *aty, &imp_gens, &mut inf_t, &mut inf_c, imp_mod, None,
                                    );
                                }
                            }
                        }
                        if !inf_t.is_empty() || !inf_c.is_empty() {
                            self.push_subst(SubstEnv {
                                types: inf_t,
                                consts: inf_c,
                                ..SubstEnv::default()
                            });
                        }
                        let mut ps = Vec::with_capacity(fb.params.len());
                        let mut ok = true;
                        for pte in &fb.params {
                            if let Ok(pt) = self.resolve_type(pte, imp_mod, None) {
                                ps.push(pt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        let ret_opt = if ok {
                            match fb.ret.as_deref() {
                                None => Some(TY_UNIT),
                                Some(rte) => self.resolve_type(rte, imp_mod, None).ok(),
                            }
                        } else {
                            None
                        };
                        self.subst_stack = saved_st;
                        if ok {
                            res_hint = Some((ps, ret_opt));
                            break;
                        }
                    }
                    if res_hint.is_some() {
                        break;
                    }
                }
                if pf.subst.is_some() {
                    self.pop_subst();
                }
                res_hint
            });
        let rpit_inner_fn_sig = if is_rpit
            && rpit_closure_hint.is_none()
            && let Some(ret_te) = &pf.decl.ret
        {
            fn find_nested_impl_fn(te: &TypeExpr) -> Option<&FnBound> {
                match &te.kind {
                    TypeExprKind::ImplFn(fb) => Some(fb.as_ref()),
                    TypeExprKind::Path { args, .. } => args.iter().find_map(|ga| match ga {
                        GenericArg::Type(t) => find_nested_impl_fn(t),
                        _ => None,
                    }),
                    TypeExprKind::Tuple(es) => es.iter().find_map(find_nested_impl_fn),
                    TypeExprKind::Ref { inner, .. } | TypeExprKind::Ptr { inner, .. } => {
                        find_nested_impl_fn(inner)
                    }
                    _ => None,
                }
            }
            if let Some(fb) = find_nested_impl_fn(ret_te) {
                if let Some(ref s) = pf.subst {
                    self.push_subst(s.clone());
                }
                let mut ps = Vec::with_capacity(fb.params.len());
                let mut ok = true;
                for pte in &fb.params {
                    if let Ok(pt) = self.resolve_type(pte, pf.mod_id, pf.self_ty) {
                        ps.push(pt);
                    } else {
                        ok = false;
                        break;
                    }
                }
                let r = fb
                    .ret
                    .as_deref()
                    .and_then(|rt| self.resolve_type(rt, pf.mod_id, pf.self_ty).ok());
                if pf.subst.is_some() {
                    self.pop_subst();
                }
                ok.then_some((ps, r))
            } else {
                None
            }
        } else {
            None
        };
        let (rpit_iter_item, rpit_iter_wrapped, rpit_future_output) = if is_rpit
            && let Some(ret_te) = &pf.decl.ret
        {
            type ImplTraitParts<'b> = (
                &'b [Vec<String>],
                &'b [(Vec<String>, Vec<GenericArg>)],
                &'b [(Vec<String>, String, TypeExpr)],
            );
            let (impl_parts_opt, wrapped): (Option<ImplTraitParts<'_>>, bool) = match &ret_te.kind {
                TypeExprKind::ImplTrait(__it) => {
                    let ImplTraitTypeExpr {
                        bounds,
                        bound_args,
                        assoc_bounds,
                    } = __it.as_ref();
                    (
                        Some((
                            bounds.as_slice(),
                            bound_args.as_slice(),
                            assoc_bounds.as_slice(),
                        )),
                        false,
                    )
                }
                TypeExprKind::Tuple(elems) => (
                    elems.iter().find_map(|el| match &el.kind {
                        TypeExprKind::ImplTrait(__it) => {
                            let ImplTraitTypeExpr {
                                bounds,
                                bound_args,
                                assoc_bounds,
                            } = __it.as_ref();
                            Some((
                                bounds.as_slice(),
                                bound_args.as_slice(),
                                assoc_bounds.as_slice(),
                            ))
                        }
                        _ => None,
                    }),
                    true,
                ),
                TypeExprKind::Path { args, .. } => (
                    args.iter().find_map(|ga| match ga {
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::ImplTrait(__it),
                            ..
                        }) => {
                            let ImplTraitTypeExpr {
                                bounds,
                                bound_args,
                                assoc_bounds,
                            } = __it.as_ref();
                            Some((
                                bounds.as_slice(),
                                bound_args.as_slice(),
                                assoc_bounds.as_slice(),
                            ))
                        }
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::Tuple(elems),
                            ..
                        }) => elems.iter().find_map(|el| match &el.kind {
                            TypeExprKind::ImplTrait(__it) => {
                                let ImplTraitTypeExpr {
                                    bounds,
                                    bound_args,
                                    assoc_bounds,
                                } = __it.as_ref();
                                Some((
                                    bounds.as_slice(),
                                    bound_args.as_slice(),
                                    assoc_bounds.as_slice(),
                                ))
                            }
                            _ => None,
                        }),
                        _ => None,
                    }),
                    true,
                ),
                _ => (None, false),
            };
            if let Some((bounds, bound_args, assoc_bounds)) = impl_parts_opt {
                if let Some(ref s) = pf.subst {
                    self.push_subst(s.clone());
                }
                let mut item = assoc_bounds.iter().find_map(|(_, aname, ate)| {
                    if aname == "Item" {
                        self.resolve_type(ate, pf.mod_id, pf.self_ty).ok()
                    } else {
                        None
                    }
                });
                let mut wrapped = wrapped;
                if item.is_none() {
                    // Extract nested `Item` from `async fn -> Result<impl Stream<Item = T>>`
                    // where `Output` is `Result<impl Stream<Item = T>>` or `impl Stream<Item = T>`.
                    fn find_nested_impl_item(te: &TypeExpr) -> Option<&TypeExpr> {
                        match &te.kind {
                            TypeExprKind::ImplTrait(__it) => {
                                let ImplTraitTypeExpr { assoc_bounds, .. } = __it.as_ref();
                                assoc_bounds
                                    .iter()
                                    .find(|(_, an, _)| an == "Item")
                                    .map(|(_, _, ate)| ate)
                            }
                            TypeExprKind::Path { args, .. } => {
                                args.iter().find_map(|ga| match ga {
                                    GenericArg::Type(t) => find_nested_impl_item(t),
                                    _ => None,
                                })
                            }
                            TypeExprKind::Tuple(es) => es.iter().find_map(find_nested_impl_item),
                            _ => None,
                        }
                    }
                    if let Some(nested_item_te) = assoc_bounds.iter().find_map(|(_, aname, ate)| {
                        (aname == "Output")
                            .then(|| find_nested_impl_item(ate))
                            .flatten()
                    }) && let Ok(it) = self.resolve_type(nested_item_te, pf.mod_id, pf.self_ty)
                    {
                        item = Some(it);
                        wrapped = true;
                    }
                }
                let mut fut_out = assoc_bounds.iter().find_map(|(_, aname, ate)| {
                    if aname == "Output" {
                        self.resolve_type(ate, pf.mod_id, pf.self_ty).ok()
                    } else {
                        None
                    }
                });
                if item.is_none() || fut_out.is_none() {
                    fn resolve_supertrait_assoc(
                        sema: &mut Sema,
                        tid: TraitId,
                        type_args: &[TypeId],
                        target_assoc: &str,
                        depth: usize,
                    ) -> Option<TypeId> {
                        if depth >= 4 {
                            return None;
                        }
                        let tr_mod = sema.traits[tid.0 as usize].mod_id;
                        let tr_gens = sema.traits[tid.0 as usize].decl.generics.clone();
                        let tr_assocs = sema.traits[tid.0 as usize].decl.supertrait_assocs.clone();
                        let tr_sba = sema.traits[tid.0 as usize]
                            .decl
                            .supertrait_bound_args
                            .clone();
                        let tr_st = sema.traits[tid.0 as usize].decl.supertraits.clone();
                        let mut subst = SubstEnv::default();
                        let mut ti = 0usize;
                        for gp in &tr_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam { name, .. } = __tp.as_ref()
                                && let Some(&ty) = type_args.get(ti)
                            {
                                subst.types.insert(name.clone(), ty);
                                ti += 1;
                            }
                        }
                        let saved = core::mem::take(&mut sema.subst_stack);
                        sema.subst_stack.push(subst);
                        let mut found = tr_assocs.iter().find_map(|(aname, ate)| {
                            if aname == target_assoc {
                                sema.resolve_type(ate, tr_mod, None).ok()
                            } else {
                                None
                            }
                        });
                        if found.is_none() {
                            for (sp, sargs) in &tr_sba {
                                if let Some(stid) = sema.resolve_trait_path(sp, tr_mod) {
                                    let stys: Vec<TypeId> = sargs
                                        .iter()
                                        .filter_map(|ga| match ga {
                                            GenericArg::Type(te) => {
                                                sema.resolve_type(te, tr_mod, None).ok()
                                            }
                                            _ => None,
                                        })
                                        .collect();
                                    if let Some(aty) = resolve_supertrait_assoc(
                                        sema,
                                        stid,
                                        &stys,
                                        target_assoc,
                                        depth + 1,
                                    ) {
                                        found = Some(aty);
                                        break;
                                    }
                                }
                            }
                        }
                        if found.is_none() {
                            for sp in &tr_st {
                                if tr_sba.iter().any(|(p, _)| p == sp) {
                                    continue;
                                }
                                if let Some(stid) = sema.resolve_trait_path(sp, tr_mod)
                                    && let Some(aty) = resolve_supertrait_assoc(
                                        sema,
                                        stid,
                                        &[],
                                        target_assoc,
                                        depth + 1,
                                    )
                                {
                                    found = Some(aty);
                                    break;
                                }
                            }
                        }
                        sema.subst_stack = saved;
                        found
                    }
                    for (bsegs, bargs) in bound_args {
                        if let Some(tid) = self.resolve_trait_path(bsegs, pf.mod_id) {
                            let btys: Vec<TypeId> = bargs
                                .iter()
                                .filter_map(|ga| match ga {
                                    GenericArg::Type(te) => {
                                        self.resolve_type(te, pf.mod_id, pf.self_ty).ok()
                                    }
                                    _ => None,
                                })
                                .collect();
                            if fut_out.is_none() {
                                fut_out = resolve_supertrait_assoc(self, tid, &btys, "Output", 0);
                            }
                            if item.is_none() {
                                item = resolve_supertrait_assoc(self, tid, &btys, "Item", 0);
                            }
                        }
                    }
                    if item.is_none() || fut_out.is_none() {
                        for bsegs in bounds {
                            if bound_args.iter().any(|(p, _)| p == bsegs) {
                                continue;
                            }
                            if let Some(tid) = self.resolve_trait_path(bsegs, pf.mod_id) {
                                if fut_out.is_none() {
                                    fut_out = resolve_supertrait_assoc(self, tid, &[], "Output", 0);
                                }
                                if item.is_none() {
                                    item = resolve_supertrait_assoc(self, tid, &[], "Item", 0);
                                }
                            }
                        }
                    }
                }
                if pf.subst.is_some() {
                    self.pop_subst();
                }
                (item, wrapped, fut_out)
            } else {
                (None, false, None)
            }
        } else {
            (None, false, None)
        };
        let rpit_result_err: Option<TypeId> = if is_rpit
            && let Some(ret_te) = &pf.decl.ret
            && let TypeExprKind::Path { segs, args } = &ret_te.kind
            && let Some(raw_gid) = self.resolve_generic_type_path(segs, pf.mod_id)
            && let eff_gid = self.unwrap_generic_type_alias(raw_gid)
            && Some(eff_gid) == self.core_result_gid()
        {
            if let Some(ref s) = pf.subst {
                self.push_subst(s.clone());
            }
            let err_opt = if raw_gid == eff_gid {
                if let Some(GenericArg::Type(err_te)) = args.get(1)
                    && !crate::rust::sema::type_expr_has_impl_trait(err_te)
                {
                    self.resolve_type(err_te, pf.mod_id, pf.self_ty).ok()
                } else {
                    None
                }
            } else {
                let mut cur_g = raw_gid;
                let mut err_res: Option<TypeId> = None;
                for _ in 0..8 {
                    let tpl = self.generic_types[cur_g.0 as usize].clone();
                    let GenericTypeKind::Alias(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: asegs,
                                args: aargs,
                            },
                        ..
                    }) = &tpl.kind
                    else {
                        break;
                    };
                    let Some(next_g) = self.resolve_generic_type_path(asegs, tpl.mod_id) else {
                        break;
                    };
                    if Some(next_g) == self.core_result_gid() {
                        if let Some(GenericArg::Type(err_te)) = aargs.get(1)
                            && !crate::rust::sema::type_expr_has_impl_trait(err_te)
                        {
                            err_res = self.resolve_type(err_te, tpl.mod_id, None).ok();
                        }
                        break;
                    }
                    if next_g == cur_g {
                        break;
                    }
                    cur_g = next_g;
                }
                err_res
            };
            if pf.subst.is_some() {
                self.pop_subst();
            }
            err_opt
        } else {
            None
        };

        let mut sig = sig;
        if is_rpit
            && let Some(item_ty) = rpit_iter_item
            && matches!(
                pf.decl.ret.as_ref().map(|r| &r.kind),
                Some(TypeExprKind::ImplTrait(_))
            )
            && body_ast.tail.as_deref().is_some_and(|t| {
                matches!(
                    &t.kind,
                    ExprKind::Call { callee, args }
                        if args.len() == 1
                            && matches!(&callee.kind, ExprKind::Path { segs, .. }
                                if segs.len() >= 2
                                    && segs[segs.len() - 2] == "Box"
                                    && segs.last().map(String::as_str) == Some("new"))
                )
            })
            && {
                fn expr_calls_fn(e: &Expr, target: &str) -> bool {
                    match &e.kind {
                        ExprKind::MethodCall(__mc) => {
                            let MethodCallExpr {
                                receiver,
                                method,
                                args,
                                ..
                            } = __mc.as_ref();
                            method == target
                                || expr_calls_fn(receiver, target)
                                || args.iter().any(|a| expr_calls_fn(a, target))
                        }
                        ExprKind::Call { callee, args } => {
                            let is_hit = matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some(target)
                            );
                            is_hit
                                || expr_calls_fn(callee, target)
                                || args.iter().any(|a| expr_calls_fn(a, target))
                        }
                        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                            block_calls_fn(block, target)
                        }
                        ExprKind::Async(__ae) => {
                            let AsyncExpr { body: block, .. } = __ae.as_ref();
                            block_calls_fn(block, target)
                        }
                        ExprKind::Closure { body, .. } => expr_calls_fn(body, target),
                        ExprKind::For(__fe) => {
                            let ForExpr { iter, body, .. } = __fe.as_ref();
                            expr_calls_fn(iter, target) || block_calls_fn(body, target)
                        }
                        ExprKind::If {
                            cond,
                            then_blk,
                            else_expr,
                        } => {
                            expr_calls_fn(cond, target)
                                || block_calls_fn(then_blk, target)
                                || else_expr
                                    .as_deref()
                                    .is_some_and(|e| expr_calls_fn(e, target))
                        }
                        ExprKind::IfLet(__il) => {
                            let IfLetExpr {
                                scrutinee,
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref();
                            expr_calls_fn(scrutinee, target)
                                || block_calls_fn(then_blk, target)
                                || else_expr
                                    .as_deref()
                                    .is_some_and(|e| expr_calls_fn(e, target))
                        }
                        ExprKind::While(__wh) => {
                            let WhileExpr { cond, body, .. } = __wh.as_ref();
                            expr_calls_fn(cond, target) || block_calls_fn(body, target)
                        }
                        ExprKind::WhileLet(__wl) => {
                            let WhileLetExpr {
                                scrutinee, body, ..
                            } = __wl.as_ref();
                            expr_calls_fn(scrutinee, target) || block_calls_fn(body, target)
                        }
                        ExprKind::Match { scrutinee, arms } => {
                            expr_calls_fn(scrutinee, target)
                                || arms.iter().any(|a| expr_calls_fn(&a.body, target))
                        }
                        ExprKind::Unary { expr: inner, .. }
                        | ExprKind::Try(inner)
                        | ExprKind::Cast { expr: inner, .. }
                        | ExprKind::Field { base: inner, .. } => expr_calls_fn(inner, target),
                        ExprKind::Binary { lhs, rhs, .. }
                        | ExprKind::Assign { lhs, rhs }
                        | ExprKind::CompoundAssign { lhs, rhs, .. }
                        | ExprKind::Index {
                            base: lhs,
                            index: rhs,
                        } => expr_calls_fn(lhs, target) || expr_calls_fn(rhs, target),
                        ExprKind::Return { value: Some(v) }
                        | ExprKind::Break { value: Some(v), .. } => expr_calls_fn(v, target),
                        ExprKind::Tuple(es) | ExprKind::Array(es) => {
                            es.iter().any(|x| expr_calls_fn(x, target))
                        }
                        _ => false,
                    }
                }
                fn block_calls_fn(b: &Block, target: &str) -> bool {
                    b.stmts.iter().any(|s| match &s.kind {
                        StmtKind::Let(__ls) => {
                            let LetStmt { init, else_blk, .. } = __ls.as_ref();
                            init.as_ref().is_some_and(|e| expr_calls_fn(e, target))
                                || else_blk
                                    .as_ref()
                                    .is_some_and(|eb| block_calls_fn(eb, target))
                        }
                        StmtKind::Expr { expr, .. } => expr_calls_fn(expr, target),
                        StmtKind::Item(_) => false,
                    }) || b.tail.as_deref().is_some_and(|t| expr_calls_fn(t, target))
                }
                block_calls_fn(&body_ast, &sig.name)
            }
            && let Some(iter_tid) = self.core_trait_id("iter", "Iterator")
            && let Some(box_gid) = self.core_box_gid()
        {
            let dyn_iter = self.types.intern_dyn_trait(DynTraitType {
                trait_id: iter_tid.0 as usize,
                name: String::from("Iterator"),
                type_args: Vec::new(),
                assoc_bindings: vec![(String::from("Item"), item_ty)],
                fn_sig: None,
            });
            if let Ok(box_dyn_iter) = self.instantiate_generic_type_mono(
                box_gid,
                vec![MonoArg::Type(dyn_iter)],
                pf.decl.span,
            ) {
                self.fn_sigs[pf.fn_id.0 as usize].ret = box_dyn_iter;
                self.fn_sigs[pf.fn_id.0 as usize].is_rpit = false;
                self.fn_sigs[pf.fn_id.0 as usize].needs_rpit_body = false;
                sig.ret = box_dyn_iter;
                sig.is_rpit = false;
                is_rpit = false;
            }
        }

        // Collect `param_name -> Target` hints from `U: Into<Target>`, `U: AsRef<Target>`,
        // `U: RangeBounds<Target>`, etc. on the enclosing generic function so calls like
        // `param.into()`, `param.as_ref()`, `range.start_bound()` resolve unambiguously.
        let mut param_into_hints = BTreeMap::new();
        let mut param_trait_bound_hints: BTreeMap<String, Vec<(TraitId, Vec<TypeId>)>> =
            BTreeMap::new();
        let mut type_param_trait_bounds: BTreeMap<String, Vec<TraitId>> = BTreeMap::new();
        let mut assoc_ty_param_bounds: BTreeMap<TypeId, Vec<TraitId>> = BTreeMap::new();
        let mut ty_trait_bound_hints: BTreeMap<TypeId, Vec<(TraitId, Vec<TypeId>)>> =
            BTreeMap::new();
        let mut type_param_vars: alloc::collections::BTreeSet<String> =
            alloc::collections::BTreeSet::new();
        if !pf.decl.generics.is_empty() || !pf.enclosing_generics.is_empty() {
            if let Some(ref s) = pf.subst {
                self.push_subst(s.clone());
            }
            for gp in pf.decl.generics.iter().chain(pf.enclosing_generics.iter()) {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bounds,
                        trait_bound_args,
                        ..
                    } = __tp.as_ref()
                {
                    let mut all_tids: Vec<TraitId> = Vec::new();
                    let mut queue: Vec<TraitId> = Vec::new();
                    for tb in trait_bounds {
                        if let Some(tid) = self.resolve_trait_path(tb, pf.mod_id)
                            && !all_tids.contains(&tid)
                        {
                            all_tids.push(tid);
                            queue.push(tid);
                        }
                    }
                    for (tpath, targs) in trait_bound_args {
                        if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                            if !all_tids.contains(&tid) {
                                all_tids.push(tid);
                                queue.push(tid);
                            }
                            if let Some(concrete_p) = self.lookup_subst_type(name) {
                                let mut resolved = Vec::new();
                                let mut ok = true;
                                for ga in targs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Ok(rt) = self.resolve_type(te, pf.mod_id, pf.self_ty)
                                        {
                                            resolved.push(rt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok && !resolved.is_empty() {
                                    let expanded = self.expand_supertrait_bound_args_for_self(
                                        tid,
                                        &resolved,
                                        Some(concrete_p),
                                    );
                                    let entry = ty_trait_bound_hints.entry(concrete_p).or_default();
                                    let pair = (tid, resolved);
                                    if !entry.contains(&pair) {
                                        entry.push(pair);
                                    }
                                    for ep in expanded {
                                        if !ep.1.is_empty() && !entry.contains(&ep) {
                                            entry.push(ep);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let concrete_p_opt = self.lookup_subst_type(name);
                    while let Some(cur_tid) = queue.pop() {
                        let tmod = self.traits[cur_tid.0 as usize].mod_id;
                        if let Some(concrete_p) = concrete_p_opt {
                            let sbargs = self.traits[cur_tid.0 as usize]
                                .decl
                                .supertrait_bound_args
                                .clone();
                            for (bpath, bargs) in &sbargs {
                                if let Some(btid) = self.resolve_trait_path(bpath, tmod) {
                                    let mut resolved = Vec::new();
                                    let mut ok = true;
                                    for ga in bargs {
                                        if let GenericArg::Type(te) = ga {
                                            if let Ok(rt) =
                                                self.resolve_type(te, tmod, Some(concrete_p))
                                            {
                                                resolved.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    if ok && !resolved.is_empty() {
                                        let entry =
                                            ty_trait_bound_hints.entry(concrete_p).or_default();
                                        let pair = (btid, resolved);
                                        if !entry.contains(&pair) {
                                            entry.push(pair);
                                        }
                                    }
                                }
                            }
                        }
                        let supers = self.traits[cur_tid.0 as usize].decl.supertraits.clone();
                        for spath in supers {
                            if let Some(stid) = self.resolve_trait_path(&spath, tmod)
                                && !all_tids.contains(&stid)
                            {
                                all_tids.push(stid);
                                queue.push(stid);
                            }
                        }
                    }
                    if !all_tids.is_empty() {
                        if let Some(concrete_p) = concrete_p_opt {
                            let entry = ty_trait_bound_hints.entry(concrete_p).or_default();
                            for &btid in &all_tids {
                                if !entry.iter().any(|(t, a)| *t == btid && a.is_empty()) {
                                    entry.push((btid, Vec::new()));
                                }
                            }
                            for &btid in &all_tids {
                                let tmod = self.traits[btid.0 as usize].mod_id;
                                let assoc_items: Vec<_> = self.traits[btid.0 as usize]
                                    .decl
                                    .items
                                    .iter()
                                    .filter_map(|it| match it {
                                        TraitItem::Type {
                                            name: aname,
                                            trait_bound_args,
                                            ..
                                        } if !trait_bound_args.is_empty() => {
                                            Some((aname.clone(), trait_bound_args.clone()))
                                        }
                                        _ => None,
                                    })
                                    .collect();
                                for (aname, trait_bound_args) in assoc_items {
                                    let Some(assoc_ty) =
                                        self.resolve_assoc_type(concrete_p, Some(btid), &aname)
                                    else {
                                        continue;
                                    };
                                    let mut a_tids = Vec::new();
                                    let mut a_q = Vec::new();
                                    let mut expanded_hints: Vec<(TraitId, Vec<TypeId>)> =
                                        Vec::new();
                                    for (bp, bargs) in &trait_bound_args {
                                        if let Some(atid) = self.resolve_trait_path(bp, tmod) {
                                            if !a_tids.contains(&atid) {
                                                a_tids.push(atid);
                                                a_q.push(atid);
                                            }
                                            let mut resolved = Vec::new();
                                            let mut ok = true;
                                            for ga in bargs {
                                                if let GenericArg::Type(te) = ga {
                                                    if let Ok(rt) = self.resolve_type(
                                                        te,
                                                        tmod,
                                                        Some(concrete_p),
                                                    ) {
                                                        resolved.push(rt);
                                                    } else {
                                                        ok = false;
                                                        break;
                                                    }
                                                }
                                            }
                                            if ok {
                                                if !resolved.is_empty() {
                                                    let pair = (atid, resolved.clone());
                                                    if !expanded_hints.contains(&pair) {
                                                        expanded_hints.push(pair);
                                                    }
                                                }
                                                for ep in self
                                                    .expand_supertrait_bound_args_for_self(
                                                        atid,
                                                        &resolved,
                                                        Some(assoc_ty),
                                                    )
                                                {
                                                    if !a_tids.contains(&ep.0) {
                                                        a_tids.push(ep.0);
                                                    }
                                                    if !ep.1.is_empty()
                                                        && !expanded_hints.contains(&ep)
                                                    {
                                                        expanded_hints.push(ep);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    while let Some(cur_a) = a_q.pop() {
                                        let amod = self.traits[cur_a.0 as usize].mod_id;
                                        let supers =
                                            self.traits[cur_a.0 as usize].decl.supertraits.clone();
                                        for sp in supers {
                                            if let Some(stid) = self.resolve_trait_path(&sp, amod)
                                                && !a_tids.contains(&stid)
                                            {
                                                a_tids.push(stid);
                                                a_q.push(stid);
                                            }
                                        }
                                    }
                                    if !expanded_hints.is_empty() {
                                        let he = ty_trait_bound_hints.entry(assoc_ty).or_default();
                                        for ep in expanded_hints {
                                            if !he.contains(&ep) {
                                                he.push(ep);
                                            }
                                        }
                                    }
                                    if !a_tids.is_empty() {
                                        let e = assoc_ty_param_bounds.entry(assoc_ty).or_default();
                                        for &atid in &a_tids {
                                            if !e.contains(&atid) {
                                                e.push(atid);
                                            }
                                        }
                                        let he = ty_trait_bound_hints.entry(assoc_ty).or_default();
                                        for atid in a_tids {
                                            if !he.iter().any(|(t, a)| *t == atid && a.is_empty()) {
                                                he.push((atid, Vec::new()));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        type_param_trait_bounds.insert(name.clone(), all_tids);
                    }
                }
            }
            let self_ty_param_name: Option<String> = if let Some(st) = pf.self_ty
                && let Some(ref sub) = pf.subst
                && sub.trait_bound_args.contains_key("__self_is_ty_param")
            {
                pf.enclosing_generics.iter().find_map(|gp| {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name,
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = __tp.as_ref()
                        && (!trait_bounds.is_empty() || !trait_bound_args.is_empty())
                        && sub.types.get(name) == Some(&st)
                    {
                        Some(name.clone())
                    } else {
                        None
                    }
                })
            } else {
                None
            };
            if let Some(ref st_gname) = self_ty_param_name
                && pf
                    .decl
                    .params
                    .first()
                    .is_some_and(|p| matches!(p, FnParam::SelfParam { .. }))
            {
                type_param_vars.insert(String::from("self"));
                if let Some(ref s) = pf.subst {
                    let entry = param_trait_bound_hints
                        .entry(String::from("self"))
                        .or_default();
                    for key in [st_gname.as_str(), "Self"] {
                        if let Some(hints) = s.trait_bound_args.get(key) {
                            for h in hints {
                                if !entry.contains(h) {
                                    entry.push(h.clone());
                                }
                            }
                        }
                    }
                }
                if let Some(btids) = type_param_trait_bounds.get(st_gname) {
                    let entry = param_trait_bound_hints
                        .entry(String::from("self"))
                        .or_default();
                    for &btid in btids {
                        if !entry.iter().any(|(t, _)| *t == btid) {
                            entry.push((btid, Vec::new()));
                        }
                    }
                }
            }
            for fp in &pf.decl.params {
                if let FnParam::Typed {
                    pat:
                        Pat {
                            kind: PatKind::Ident { name: pname, .. },
                            ..
                        },
                    ty,
                    ..
                } = fp
                {
                    let inner_ty = match &ty.kind {
                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                        _ => ty,
                    };
                    if let TypeExprKind::ImplTrait(__it) = &inner_ty.kind
                        && let ImplTraitTypeExpr {
                            bounds, bound_args, ..
                        } = __it.as_ref()
                    {
                        if !bounds.is_empty() || !bound_args.is_empty() {
                            type_param_vars.insert(pname.clone());
                        }
                        for (tpath, targs) in bound_args {
                            let tlast = tpath.last().map(String::as_str);
                            if tlast == Some("Into")
                                && let Some(GenericArg::Type(target_te)) = targs.first()
                                && let Ok(target_ty) =
                                    self.resolve_type(target_te, pf.mod_id, pf.self_ty)
                            {
                                param_into_hints.insert(pname.clone(), target_ty);
                            }
                            if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                                let mut resolved = Vec::new();
                                let mut ok = true;
                                for ga in targs {
                                    if let GenericArg::Type(te) = ga {
                                        if let Ok(rt) = self.resolve_type(te, pf.mod_id, pf.self_ty)
                                        {
                                            resolved.push(rt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                                if ok && !resolved.is_empty() {
                                    param_trait_bound_hints
                                        .entry(pname.clone())
                                        .or_default()
                                        .push((tid, resolved));
                                }
                            }
                        }
                        for tpath in bounds {
                            if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                                let entry =
                                    param_trait_bound_hints.entry(pname.clone()).or_default();
                                if !entry.iter().any(|(t, _)| *t == tid) {
                                    entry.push((tid, Vec::new()));
                                }
                            }
                        }
                        continue;
                    }
                    let TypeExprKind::Path { segs, args } = &inner_ty.kind else {
                        continue;
                    };
                    if segs.len() == 2 && args.is_empty() {
                        // Associated type of a generic type parameter (e.g. `t: I::Ty` where
                        // `I: Interner` and `trait Interner { type Ty: inherent::Ty<Self>; }`):
                        // record its associated-type trait bounds so inherent methods on the
                        // monomorphized concrete type do not shadow the trait's methods.
                        let base_gname = if segs[0] == "Self"
                            && let Some(ref st_gname) = self_ty_param_name
                        {
                            st_gname
                        } else {
                            &segs[0]
                        };
                        let assoc_name = &segs[1];
                        let mut assoc_trait_bounds: Vec<(usize, Vec<String>, Vec<GenericArg>)> =
                            Vec::new();
                        for gp in pf.decl.generics.iter().chain(pf.enclosing_generics.iter()) {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name,
                                    trait_bounds,
                                    trait_bound_args,
                                    ..
                                } = __tp.as_ref()
                                && name == base_gname
                            {
                                let all_tpaths = trait_bounds
                                    .iter()
                                    .chain(trait_bound_args.iter().map(|(p, _)| p));
                                for tpath in all_tpaths {
                                    if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                                        let tr = &self.traits[tid.0 as usize];
                                        for item in &tr.decl.items {
                                            if let TraitItem::Type {
                                                name: tname,
                                                trait_bound_args: abounds,
                                                ..
                                            } = item
                                                && tname == assoc_name
                                            {
                                                for (ap, aa) in abounds {
                                                    assoc_trait_bounds.push((
                                                        tr.mod_id,
                                                        ap.clone(),
                                                        aa.clone(),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if !assoc_trait_bounds.is_empty() {
                            type_param_vars.insert(pname.clone());
                            let base_concrete = self
                                .subst_stack
                                .last()
                                .and_then(|s| s.types.get(base_gname).copied());
                            for (tr_mod, apath, aargs) in assoc_trait_bounds {
                                if let Some(atid) = self.resolve_trait_path(&apath, tr_mod) {
                                    let mut resolved = Vec::new();
                                    let mut ok = true;
                                    for ga in &aargs {
                                        if let GenericArg::Type(te) = ga {
                                            if let Ok(rt) =
                                                self.resolve_type(te, tr_mod, base_concrete)
                                            {
                                                resolved.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    let entry =
                                        param_trait_bound_hints.entry(pname.clone()).or_default();
                                    if ok && !resolved.is_empty() {
                                        entry.push((atid, resolved));
                                    } else if !entry.iter().any(|(t, _)| *t == atid) {
                                        entry.push((atid, Vec::new()));
                                    }
                                    // Also collect transitive supertraits (e.g. `inherent::Ty<I>: IntoKind`)
                                    // so methods declared on supertraits (like `IntoKind::kind`) are
                                    // recognized as trait-bound methods rather than shadowed by inherent methods.
                                    let mut super_q = vec![atid];
                                    let mut super_seen = vec![atid];
                                    while let Some(cur_tid) = super_q.pop() {
                                        let cur_tr = &self.traits[cur_tid.0 as usize];
                                        let cur_mod = cur_tr.mod_id;
                                        let mut next_tids = Vec::new();
                                        for sp in cur_tr.decl.supertraits.iter().chain(
                                            cur_tr
                                                .decl
                                                .supertrait_bound_args
                                                .iter()
                                                .map(|(p, _)| p),
                                        ) {
                                            if let Some(stid) = self.resolve_trait_path(sp, cur_mod)
                                                && !super_seen.contains(&stid)
                                            {
                                                super_seen.push(stid);
                                                next_tids.push(stid);
                                            }
                                        }
                                        for stid in next_tids {
                                            if !entry.iter().any(|(t, _)| *t == stid) {
                                                entry.push((stid, Vec::new()));
                                            }
                                            super_q.push(stid);
                                        }
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    if segs.len() != 1 || !args.is_empty() {
                        continue;
                    }
                    let gname = if segs[0] == "Self"
                        && let Some(ref st_gname) = self_ty_param_name
                    {
                        st_gname
                    } else {
                        &segs[0]
                    };
                    for gp in pf.decl.generics.iter().chain(pf.enclosing_generics.iter()) {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name,
                                trait_bounds,
                                trait_bound_args,
                                ..
                            } = __tp.as_ref()
                            && name == gname
                        {
                            if !trait_bounds.is_empty() || !trait_bound_args.is_empty() {
                                type_param_vars.insert(pname.clone());
                            }
                            for (tpath, targs) in trait_bound_args {
                                let tlast = tpath.last().map(String::as_str);
                                if tlast == Some("Into")
                                    && let Some(GenericArg::Type(target_te)) = targs.first()
                                    && let Ok(target_ty) =
                                        self.resolve_type(target_te, pf.mod_id, pf.self_ty)
                                {
                                    param_into_hints.insert(pname.clone(), target_ty);
                                }
                                if let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) {
                                    let mut resolved = Vec::new();
                                    let mut ok = true;
                                    for ga in targs {
                                        if let GenericArg::Type(te) = ga {
                                            if let Ok(rt) =
                                                self.resolve_type(te, pf.mod_id, pf.self_ty)
                                            {
                                                resolved.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    if ok && !resolved.is_empty() {
                                        param_trait_bound_hints
                                            .entry(pname.clone())
                                            .or_default()
                                            .push((tid, resolved));
                                    }
                                }
                            }
                            if let Some(btids) = type_param_trait_bounds.get(gname) {
                                let entry =
                                    param_trait_bound_hints.entry(pname.clone()).or_default();
                                for &btid in btids {
                                    if !entry.iter().any(|(t, _)| *t == btid) {
                                        let tr_mod = self.traits[btid.0 as usize].mod_id;
                                        let tr_gens =
                                            self.traits[btid.0 as usize].decl.generics.clone();
                                        let mut def_args = Vec::new();
                                        for gp in &tr_gens {
                                            if let GenericParam::Type(__tp) = gp
                                                && let TypeGenericParam {
                                                    default: Some(def_te),
                                                    ..
                                                } = __tp.as_ref()
                                                && let Ok(dt) =
                                                    self.resolve_type(def_te, tr_mod, None)
                                            {
                                                def_args.push(dt);
                                            } else {
                                                break;
                                            }
                                        }
                                        entry.push((btid, def_args));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (lhs_te, tpath, targs) in &pf.decl.where_trait_bounds {
                if let Ok(lhs_ty) = self.resolve_type(lhs_te, pf.mod_id, pf.self_ty)
                    && let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id)
                {
                    if !targs.is_empty() {
                        let mut resolved = Vec::new();
                        let mut ok = true;
                        for ga in targs {
                            if let GenericArg::Type(te) = ga {
                                if let Ok(rt) = self.resolve_type(te, pf.mod_id, pf.self_ty) {
                                    resolved.push(rt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if ok && !resolved.is_empty() {
                            let entry = ty_trait_bound_hints.entry(lhs_ty).or_default();
                            let pair = (tid, resolved);
                            if !entry.contains(&pair) {
                                entry.push(pair);
                            }
                        }
                    } else {
                        let mut seen = vec![tid];
                        let mut q = vec![tid];
                        while let Some(cur_tid) = q.pop() {
                            let tmod = self.traits[cur_tid.0 as usize].mod_id;
                            let supers = self.traits[cur_tid.0 as usize].decl.supertraits.clone();
                            for spath in supers {
                                if let Some(stid) = self.resolve_trait_path(&spath, tmod)
                                    && !seen.contains(&stid)
                                {
                                    seen.push(stid);
                                    q.push(stid);
                                }
                            }
                        }
                        let entry = ty_trait_bound_hints.entry(lhs_ty).or_default();
                        for &btid in &seen {
                            if !entry.iter().any(|(t, a)| *t == btid && a.is_empty()) {
                                entry.push((btid, Vec::new()));
                            }
                        }
                        if let TypeExprKind::Path { segs, args } = &lhs_te.kind
                            && segs.len() == 1
                            && args.is_empty()
                        {
                            let tp_entry =
                                type_param_trait_bounds.entry(segs[0].clone()).or_default();
                            for &btid in &seen {
                                if !tp_entry.contains(&btid) {
                                    tp_entry.push(btid);
                                }
                            }
                        }
                    }
                }
            }
            for (lhs_te, tpath, _, _) in &pf.decl.where_assoc_bounds {
                if let Ok(lhs_ty) = self.resolve_type(lhs_te, pf.mod_id, pf.self_ty)
                    && let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id)
                {
                    let entry = ty_trait_bound_hints.entry(lhs_ty).or_default();
                    if !entry.iter().any(|(t, a)| *t == tid && a.is_empty()) {
                        entry.push((tid, Vec::new()));
                    }
                }
            }
            if let Some(ref s) = pf.subst {
                for (gname, btids) in &type_param_trait_bounds {
                    let Some(&concrete_ty) = s.types.get(gname) else {
                        continue;
                    };
                    for &btid in btids {
                        let tr_mod = self.traits[btid.0 as usize].mod_id;
                        let assoc_bounds: Vec<_> = self.traits[btid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .filter_map(|it| match it {
                                TraitItem::Type {
                                    name: aname,
                                    trait_bound_args,
                                    ..
                                } if !trait_bound_args.is_empty() => {
                                    Some((aname.clone(), trait_bound_args.clone()))
                                }
                                _ => None,
                            })
                            .collect();
                        for (aname, trait_bound_args) in &assoc_bounds {
                            if let Some(assoc_ty) =
                                self.resolve_assoc_type(concrete_ty, Some(btid), aname)
                            {
                                let mut a_tids = Vec::new();
                                let mut a_q = Vec::new();
                                for (tpath, targs) in trait_bound_args {
                                    if let Some(bound_tid) = self.resolve_trait_path(tpath, tr_mod)
                                    {
                                        if !a_tids.contains(&bound_tid) {
                                            a_tids.push(bound_tid);
                                            a_q.push(bound_tid);
                                        }
                                        let mut resolved = Vec::new();
                                        let mut ok = true;
                                        for ga in targs {
                                            if let GenericArg::Type(te) = ga {
                                                if let Ok(rt) =
                                                    self.resolve_type(te, tr_mod, Some(concrete_ty))
                                                {
                                                    resolved.push(rt);
                                                } else {
                                                    ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                        if ok {
                                            let expanded = self
                                                .expand_supertrait_bound_args_for_self(
                                                    bound_tid,
                                                    &resolved,
                                                    Some(assoc_ty),
                                                );
                                            let entry =
                                                ty_trait_bound_hints.entry(assoc_ty).or_default();
                                            let pair = (bound_tid, resolved);
                                            if !entry.contains(&pair) {
                                                entry.push(pair);
                                            }
                                            for ep in expanded {
                                                if !a_tids.contains(&ep.0) {
                                                    a_tids.push(ep.0);
                                                }
                                                if !ep.1.is_empty() && !entry.contains(&ep) {
                                                    entry.push(ep);
                                                }
                                            }
                                        }
                                    }
                                }
                                while let Some(cur_a) = a_q.pop() {
                                    let amod = self.traits[cur_a.0 as usize].mod_id;
                                    let supers =
                                        self.traits[cur_a.0 as usize].decl.supertraits.clone();
                                    for sp in supers {
                                        if let Some(stid) = self.resolve_trait_path(&sp, amod)
                                            && !a_tids.contains(&stid)
                                        {
                                            a_tids.push(stid);
                                            a_q.push(stid);
                                        }
                                    }
                                }
                                if !a_tids.is_empty() {
                                    let ae = assoc_ty_param_bounds.entry(assoc_ty).or_default();
                                    for &atid in &a_tids {
                                        if !ae.contains(&atid) {
                                            ae.push(atid);
                                        }
                                    }
                                    let he = ty_trait_bound_hints.entry(assoc_ty).or_default();
                                    for atid in a_tids {
                                        if !he.iter().any(|(t, a)| *t == atid && a.is_empty()) {
                                            he.push((atid, Vec::new()));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if pf.subst.is_some() {
                self.pop_subst();
            }
        }
        if let Some(ref s) = pf.subst {
            for (pname, hints) in &s.trait_bound_args {
                if pname == "Self" {
                    if let Some(st) = pf.self_ty {
                        let entry = ty_trait_bound_hints.entry(st).or_default();
                        for h in hints {
                            if !entry.contains(h) {
                                entry.push(h.clone());
                            }
                        }
                    }
                    if type_param_vars.contains("self")
                        && pf
                            .decl
                            .params
                            .first()
                            .is_some_and(|p| matches!(p, FnParam::SelfParam { .. }))
                    {
                        let entry = param_trait_bound_hints
                            .entry(String::from("self"))
                            .or_default();
                        for h in hints {
                            if !h.1.is_empty() {
                                entry.retain(|(t, a)| !(*t == h.0 && a.is_empty()));
                            }
                            if !entry.contains(h) {
                                entry.push(h.clone());
                            }
                        }
                    }
                    continue;
                }
                if pname == "self" {
                    type_param_vars.insert(String::from("self"));
                    let entry = param_trait_bound_hints
                        .entry(String::from("self"))
                        .or_default();
                    for h in hints {
                        if !entry.contains(h) {
                            entry.push(h.clone());
                        }
                    }
                    continue;
                }
                if let Some(&cp) = s.types.get(pname) {
                    let entry = ty_trait_bound_hints.entry(cp).or_default();
                    for h in hints {
                        if !entry.contains(h) {
                            entry.push(h.clone());
                        }
                    }
                }
            }
            for (&lty, hints) in &s.ty_trait_bound_args {
                let entry = ty_trait_bound_hints.entry(lty).or_default();
                for h in hints {
                    if !entry.contains(h) {
                        entry.push(h.clone());
                    }
                }
            }
        }
        if let Some(top_subst) = self.subst_stack.last_mut() {
            for (gname, btids) in &type_param_trait_bounds {
                let entry = top_subst.trait_bound_args.entry(gname.clone()).or_default();
                for &btid in btids {
                    if !entry.iter().any(|(t, a)| *t == btid && a.is_empty()) {
                        entry.push((btid, Vec::new()));
                    }
                }
            }
        }

        let extract_nom_ie = |sema: &Sema, ty: TypeId| -> Option<(TypeId, TypeId)> {
            let TypeKind::Enum(res_et) = sema.types.get(ty) else {
                return None;
            };
            let ok_v = res_et
                .variants
                .iter()
                .find(|v| v.name == "Ok" && v.fields.len() == 1)?;
            let err_v = res_et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)?;
            let TypeKind::Tuple(ok_tup) = sema.types.get(ok_v.fields[0].ty) else {
                return None;
            };
            if ok_tup.elems.len() != 2 {
                return None;
            }
            let TypeKind::Enum(err_et) = sema.types.get(err_v.fields[0].ty) else {
                return None;
            };
            let has_inc = err_et.variants.iter().any(|v| v.name == "Incomplete");
            let has_fail = err_et.variants.iter().any(|v| v.name == "Failure");
            let nom_e_v = err_et
                .variants
                .iter()
                .find(|v| v.name == "Error" && v.fields.len() == 1)?;
            if has_inc && has_fail {
                Some((ok_tup.elems[0], nom_e_v.fields[0].ty))
            } else {
                None
            }
        };
        let extract_winnow_ie = |sema: &Sema,
                                 params: &[TypeId],
                                 has_self: bool,
                                 ret: TypeId|
         -> Option<(TypeId, TypeId)> {
            if params.len() < usize::from(has_self) + 1 {
                return None;
            }
            let p0 = *params.get(usize::from(has_self))?;
            let TypeKind::Ref {
                mutable: true,
                inner: inp_ty,
            } = *sema.types.get(p0)
            else {
                return None;
            };
            let TypeKind::Enum(res_et) = sema.types.get(ret) else {
                return None;
            };
            let err_v = res_et
                .variants
                .iter()
                .find(|v| v.name == "Err" && v.fields.len() == 1)?;
            let err_mode_ty = err_v.fields[0].ty;
            let TypeKind::Enum(em_et) = sema.types.get(err_mode_ty) else {
                return None;
            };
            let has_bt = em_et.variants.iter().any(|v| v.name == "Backtrack");
            let has_cut = em_et.variants.iter().any(|v| v.name == "Cut");
            if has_bt && has_cut {
                Some((inp_ty, err_mode_ty))
            } else {
                None
            }
        };
        let extract_rpit_parser_ioe =
            |sema: &mut Sema| -> Option<(TypeId, Option<TypeId>, TypeId, bool)> {
                let ret_te = pf.decl.ret.as_ref()?;
                let TypeExprKind::ImplTrait(__it) = &ret_te.kind else {
                    return None;
                };
                let ImplTraitTypeExpr {
                    bound_args,
                    assoc_bounds,
                    ..
                } = __it.as_ref();
                for (bp, ba) in bound_args {
                    let last = bp.last().map(String::as_str);
                    if matches!(last, Some("Parser" | "ModalParser"))
                        && let Some(tid) = sema.resolve_trait_path(bp, pf.mod_id)
                    {
                        let is_winnow = last == Some("ModalParser")
                            || sema.traits[tid.0 as usize].decl.items.iter().any(
                                |it| matches!(it, TraitItem::Fn(fd) if fd.name == "parse_next"),
                            );
                        let is_nom =
                            !is_winnow
                                && ba.len() == 3
                                && sema.traits[tid.0 as usize].decl.items.iter().any(
                                    |it| matches!(it, TraitItem::Fn(fd) if fd.name == "parse"),
                                );
                        if !is_winnow && !is_nom {
                            continue;
                        }
                        let Some(GenericArg::Type(i_te)) = ba.first() else {
                            continue;
                        };
                        let e_te_opt = if let Some(GenericArg::Type(e_te)) = ba.get(2) {
                            Some(e_te)
                        } else if last == Some("Parser") {
                            assoc_bounds
                                .iter()
                                .find(|(abp, aname, _)| {
                                    abp.last().map(String::as_str) == Some("Parser")
                                        && aname == "Error"
                                })
                                .map(|(_, _, ate)| ate)
                        } else {
                            None
                        };
                        let Some(e_te) = e_te_opt else {
                            continue;
                        };
                        let i_ty = sema.resolve_type(i_te, pf.mod_id, pf.self_ty).ok()?;
                        let o_ty = match ba.get(1) {
                            Some(GenericArg::Type(o_te)) => {
                                sema.resolve_type(o_te, pf.mod_id, pf.self_ty).ok()
                            }
                            _ => None,
                        };
                        let mut e_ty = sema.resolve_type(e_te, pf.mod_id, pf.self_ty).ok()?;
                        if is_nom {
                            return Some((i_ty, o_ty, e_ty, true));
                        }
                        let wraps_err_mode = last == Some("ModalParser")
                            || (last == Some("Parser")
                                && sema.resolve_trait_path(bp, pf.mod_id).is_some_and(|tid| {
                                    sema.traits[tid.0 as usize].decl.items.iter().any(|it| {
                                        matches!(
                                            it,
                                            TraitItem::Fn(fd)
                                                if fd.name == "parse_next"
                                                    && matches!(
                                                        fd.ret.as_ref().map(|r| &r.kind),
                                                        Some(TypeExprKind::Path { segs, .. })
                                                            if matches!(
                                                                segs.last().map(String::as_str),
                                                                Some("PResult" | "ModalResult")
                                                            )
                                                    )
                                        )
                                    })
                                }));
                        if wraps_err_mode
                            && let Some(tid) = sema.resolve_trait_path(bp, pf.mod_id)
                            && let Some(em_gid) = sema.resolve_generic_type_path(
                                &[
                                    String::from("crate"),
                                    String::from("error"),
                                    String::from("ErrMode"),
                                ],
                                sema.traits[tid.0 as usize].mod_id,
                            )
                            && let Ok(em_ty) = sema.instantiate_generic_type_mono(
                                em_gid,
                                vec![MonoArg::Type(e_ty)],
                                ret_te.span,
                            )
                        {
                            e_ty = em_ty;
                        }
                        return Some((i_ty, o_ty, e_ty, false));
                    }
                }
                None
            };
        let rpit_parser_ioe = extract_rpit_parser_ioe(self);
        #[cfg(feature = "std")]
        if std::env::var_os("BADC_TRACE_ERRORS").is_some()
            && self.modules[pf.mod_id]
                .path_prefix
                .contains("wax::token::parse")
            && matches!(
                pf.decl.name.as_str(),
                "concatenation" | "glob" | "wildcard" | "annotate" | "flags"
            )
        {
            eprintln!(
                "[BADC_TRACE_WAX] fn={} fid={} is_rpit={} rpit_parser_ioe={:?} pre_hint={:?}",
                pf.decl.name,
                pf.fn_id.0,
                is_rpit,
                rpit_parser_ioe.is_some(),
                rpit_closure_hint.as_ref().map(|(ps, r)| (
                    ps.iter()
                        .map(|t| self.types.type_name(*t))
                        .collect::<Vec<_>>(),
                    r.map(|t| self.types.type_name(t)),
                ))
            );
        }
        let rpit_closure_hint = rpit_closure_hint.or_else(|| {
            let (i_ty, Some(o_ty), e_ty, is_nom) = rpit_parser_ioe? else {
                return None;
            };
            let rgid = self.core_result_gid()?;
            if is_nom {
                let nom_err_ty = pf
                    .decl
                    .ret
                    .as_ref()
                    .and_then(|rt| match &rt.kind {
                        TypeExprKind::ImplTrait(__it) => {
                            let ImplTraitTypeExpr { bound_args, .. } = __it.as_ref();
                            bound_args.iter().find_map(|(bp, _)| {
                                (bp.last().map(String::as_str) == Some("Parser"))
                                    .then(|| self.resolve_trait_path(bp, pf.mod_id))
                                    .flatten()
                            })
                        }
                        _ => None,
                    })
                    .and_then(|tid| {
                        let tmod = self.traits[tid.0 as usize].mod_id;
                        self.resolve_generic_type_path(&[String::from("Err")], tmod)
                            .or_else(|| {
                                self.resolve_generic_type_path(
                                    &[String::from("crate"), String::from("Err")],
                                    tmod,
                                )
                            })
                    })
                    .and_then(|egid| {
                        self.instantiate_generic_type_mono(
                            egid,
                            vec![MonoArg::Type(e_ty)],
                            pf.decl.span,
                        )
                        .ok()
                    })?;
                let ok_tup = self.types.intern_tuple(vec![i_ty, o_ty]);
                let res_ty = self
                    .instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(ok_tup), MonoArg::Type(nom_err_ty)],
                        pf.decl.span,
                    )
                    .ok()?;
                return Some((vec![i_ty], Some(res_ty)));
            }
            let res_ty = self
                .instantiate_generic_type_mono(
                    rgid,
                    vec![MonoArg::Type(o_ty), MonoArg::Type(e_ty)],
                    pf.decl.span,
                )
                .ok()?;
            let mut_i = self.types.intern_ref(true, i_ty);
            Some((vec![mut_i], Some(res_ty)))
        });
        let nom_parser_ie = extract_nom_ie(self, sig.ret)
            .or_else(|| {
                rpit_closure_hint
                    .as_ref()
                    .and_then(|(_, r)| (*r).and_then(|rt| extract_nom_ie(self, rt)))
            })
            .or_else(|| extract_winnow_ie(self, &sig.params, sig.self_param.is_some(), sig.ret))
            .or_else(|| rpit_parser_ioe.map(|(i, _, e, _)| (i, e)));

        let mut bc = BodyChecker {
            sema: self,
            mod_id: pf.mod_id,
            file: pf.file,
            current_fn_id: Some(pf.fn_id),
            self_ty: pf.self_ty,
            impl_trait_id: pf.impl_trait_id,
            ret_ty: sig.ret,
            is_inferring_ret: is_rpit,
            rpit_needs_recheck: false,
            inferred_ret: None,
            provisional_try_ret: None,
            provisional_result_ok: None,
            provisional_result_err: rpit_result_err,
            provisional_either_arm: None,
            closure_known_param_hints: Vec::new(),
            closure_local_inits: BTreeMap::new(),
            partial_rpit_ret,
            rpit_sig: sig.rpit_sig.clone(),
            rpit_iter_item,
            rpit_iter_wrapped,
            rpit_future_output,
            rpit_deref_target,
            arg_future_output: None,
            expected_closure_sig: rpit_closure_hint.clone(),
            expected_rpit_assoc: None,
            nom_parser_ie,
            split_tuple_try_ok: false,
            expected_closure_iter_item: None,
            rpit_inner_fn_sig,
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
            hint_collect_container: None,
            expected_iter_elem_trait_bound: None,
            pending_arg0_hint: None,
            try_ok_hint: None,
            try_err_hint: None,
            try_block_label: None,
            outer_fn_ret_ty: None,
            param_into_hints,
            param_trait_bound_hints,
            type_param_trait_bounds,
            assoc_ty_param_bounds,
            ty_trait_bound_hints,
            type_param_vars,
            locals: Vec::new(),
            uninit_locals: alloc::collections::BTreeSet::new(),
            scopes: vec![BTreeMap::new()],
            local_consts: vec![BTreeMap::new()],
            local_const_restores: vec![Vec::new()],
            local_type_restores: vec![Vec::new()],
            local_fn_restores: vec![Vec::new()],
            local_extern_fn_restores: vec![Vec::new()],
            local_static_restores: vec![Vec::new()],
            local_submod_restores: vec![Vec::new()],
            local_mod_restores: vec![None],
            or_pat_bindings: None,
            loops: Vec::new(),
            captured_env: None,
            async_ref_captures: BTreeMap::new(),
            async_field_captures: BTreeMap::new(),
            in_async: false,
            hint_env: HintEnv::new(),
            hint_target_gid: None,
            hint_inner_target_gid: None,
            hint_target_seed_types: BTreeMap::new(),
            hint_ctor_chain: Vec::new(),
            hint_partial_idx_ty: None,
            hint_partial_val_ty: None,
            hint_partial_array_len: None,
            hint_partial_tuple_slots: Vec::new(),
            hint_call_ret_tuple: None,
            pending_alias_target_rhs: None,
            hint_option_array_len: None,
            hint_prefer_slice: false,
            hint_prefer_int: false,
            in_pat_hint_scan: false,
            ctor_hint_depth: 0,
            closure_sig_infer_depth: 0,
            deref_active: Vec::new(),
            deferred_empty_vecs: BTreeMap::new(),
            layer_subscriber_hint: None,
            rechecking_deferred_block: false,
            deferred_recheck_closures: BTreeMap::new(),
            cur_local_block_span: Span::DUMMY,
            solved_call_hints: BTreeMap::new(),
        };

        // Bind parameters (including pattern destructuring in parameter lists).
        let mut params = Vec::with_capacity(sig.params.len());
        let mut param_destruct_stmts = Vec::new();
        for (i, p) in pf.decl.params.iter().enumerate() {
            let pty = sig.params[i];
            match p {
                FnParam::SelfParam { is_mut, span, .. } => {
                    let lid = bc.alloc_local(String::from("self"), pty, *is_mut, true, *span);
                    bc.bind_local(String::from("self"), lid);
                    params.push((lid, pty));
                }
                FnParam::Typed { pat, span, .. } => match &pat.kind {
                    PatKind::Ident {
                        is_mut,
                        name,
                        subpat: None,
                        ..
                    } => {
                        let lid = bc.alloc_local(name.clone(), pty, *is_mut, true, *span);
                        bc.bind_local(name.clone(), lid);
                        params.push((lid, pty));
                    }
                    PatKind::Wildcard => {
                        let lid = bc.alloc_local(format!("__arg{i}"), pty, false, true, *span);
                        params.push((lid, pty));
                    }
                    _ => {
                        let lid = bc.alloc_local(format!("__arg{i}"), pty, false, true, *span);
                        params.push((lid, pty));
                        let hpat = bc.check_pat(pat, pty)?;
                        param_destruct_stmts.push(HirStmt::Let {
                            pat: Box::new(hpat),
                            init: Some(Box::new(HirExpr {
                                kind: HirExprKind::Local(lid),
                                ty: pty,
                                span: *span,
                            })),
                            span: *span,
                        });
                    }
                },
            }
        }

        let params_locals_len = bc.locals.len();
        let params_scopes = if is_rpit {
            Some(bc.scopes.clone())
        } else {
            None
        };
        let exp_body = if is_rpit { None } else { Some(sig.ret) };
        let pre_rpit_wl = bc.sema.mono_worklist.len();
        let mut body = bc.check_block(&body_ast, exp_body)?;
        let final_ret = if is_rpit {
            let inferred = bc
                .inferred_ret
                .filter(|&t| t != TY_NEVER)
                .or_else(|| body.tail.as_ref().map(|t| t.ty).filter(|&t| t != TY_NEVER))
                .or(if body.tail.is_none() {
                    Some(TY_UNIT)
                } else {
                    None
                });
            let Some(concrete_ret) = inferred else {
                return Err(RustError::new(
                    Phase::Sema,
                    body_ast.span,
                    format!("could not infer concrete return type for `{}`", sig.name),
                ));
            };
            if let Some((egid, prev_idx, _)) = bc.provisional_either_arm
                && bc
                    .sema
                    .mono_type_origin
                    .get(&concrete_ret)
                    .is_some_and(|&(g, _)| g == egid)
                && let TypeKind::Enum(et) = bc.sema.types.get(concrete_ret).clone()
                && let Some(variant) = et.variants.get(prev_idx)
            {
                patch_provisional_either_block(
                    &mut body,
                    concrete_ret,
                    prev_idx,
                    variant.discriminant,
                );
            }
            if bc.rpit_needs_recheck
                && let Some(saved_scopes) = params_scopes
            {
                bc.sema.discard_mono_worklist_from(pre_rpit_wl);
                bc.locals.truncate(params_locals_len);
                bc.scopes = saved_scopes;
                bc.uninit_locals.clear();
                bc.loops.clear();
                bc.deferred_empty_vecs.clear();
                bc.hint_env = HintEnv::new();
                bc.is_inferring_ret = false;
                bc.rpit_needs_recheck = false;
                bc.partial_rpit_ret = None;
                bc.rpit_inner_fn_sig = None;
                bc.ret_ty = concrete_ret;
                bc.inferred_ret = Some(concrete_ret);
                bc.provisional_try_ret = None;
                bc.provisional_result_ok = None;
                bc.provisional_result_err = None;
                bc.provisional_either_arm = None;
                bc.rechecking_deferred_block = true;
                let recheck_res = bc.check_block(&body_ast, Some(concrete_ret));
                bc.rechecking_deferred_block = false;
                body = recheck_res?;
            }
            super::closures::patch_provisional_try_block(&mut body, concrete_ret, &bc.sema.types);
            if let Some(tail) = body.tail.take() {
                let coerced = bc.coerce_expr(*tail, concrete_ret)?;
                body.ty = concrete_ret;
                body.tail = Some(Box::new(coerced));
            }
            concrete_ret
        } else {
            // Coerce tail expression to declared return type if needed.
            if let Some(tail) = body.tail.take() {
                let coerced = bc.coerce_expr(*tail, sig.ret)?;
                body.ty = sig.ret;
                body.tail = Some(Box::new(coerced));
            } else if body.ty != TY_NEVER && sig.ret != TY_UNIT {
                // Allow functions whose statements all end in `return` / diverging exprs.
                let ends_diverging = body.stmts.last().is_some_and(
                    |s| matches!(s, HirStmt::Expr { expr, .. } if expr.ty == TY_NEVER),
                );
                if !ends_diverging {
                    return Err(RustError::new(
                        Phase::Sema,
                        body_ast.span,
                        format!(
                            "mismatched return type in `{}`: expected `{}`, found `()`",
                            sig.name,
                            bc.sema.types.type_name(sig.ret)
                        ),
                    ));
                }
            }
            sig.ret
        };
        if !param_destruct_stmts.is_empty() {
            param_destruct_stmts.extend(body.stmts);
            body.stmts = param_destruct_stmts;
        }

        let locals = bc.locals;
        Ok(HirFn {
            id: pf.fn_id,
            name: sig.name,
            link_name: sig.link_name,
            is_exported: sig.is_exported,
            is_c_abi: sig.is_c_abi,
            is_inline: sig.is_inline,
            is_always_inline: sig.is_always_inline,
            is_noinline: sig.is_noinline,
            is_cold: sig.is_cold,
            params,
            ret: final_ret,
            locals,
            body,
            async_meta: None,
            file: pf.file,
            span: pf.decl.span,
        })
    }
}

impl<'a> BodyChecker<'a> {
    pub(super) fn new_minimal(sema: &'a mut Sema, mod_id: usize, file: FileId) -> Self {
        Self {
            sema,
            mod_id,
            file,
            current_fn_id: None,
            self_ty: None,
            impl_trait_id: None,
            ret_ty: TY_UNIT,
            is_inferring_ret: false,
            rpit_needs_recheck: false,
            inferred_ret: None,
            provisional_try_ret: None,
            provisional_result_ok: None,
            provisional_result_err: None,
            provisional_either_arm: None,
            closure_known_param_hints: Vec::new(),
            closure_local_inits: BTreeMap::new(),
            partial_rpit_ret: None,
            rpit_sig: None,
            rpit_iter_item: None,
            rpit_iter_wrapped: false,
            rpit_future_output: None,
            rpit_deref_target: None,
            arg_future_output: None,
            expected_closure_sig: None,
            expected_rpit_assoc: None,
            nom_parser_ie: None,
            split_tuple_try_ok: false,
            expected_closure_iter_item: None,
            rpit_inner_fn_sig: None,
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
            hint_collect_container: None,
            expected_iter_elem_trait_bound: None,
            pending_arg0_hint: None,
            try_ok_hint: None,
            try_err_hint: None,
            try_block_label: None,
            outer_fn_ret_ty: None,
            param_into_hints: BTreeMap::new(),
            param_trait_bound_hints: BTreeMap::new(),
            type_param_trait_bounds: BTreeMap::new(),
            assoc_ty_param_bounds: BTreeMap::new(),
            ty_trait_bound_hints: BTreeMap::new(),
            type_param_vars: alloc::collections::BTreeSet::new(),
            locals: Vec::new(),
            uninit_locals: alloc::collections::BTreeSet::new(),
            scopes: vec![BTreeMap::new()],
            local_consts: vec![BTreeMap::new()],
            local_const_restores: vec![Vec::new()],
            local_type_restores: vec![Vec::new()],
            local_fn_restores: vec![Vec::new()],
            local_extern_fn_restores: vec![Vec::new()],
            local_static_restores: vec![Vec::new()],
            local_submod_restores: vec![Vec::new()],
            local_mod_restores: vec![None],
            or_pat_bindings: None,
            loops: Vec::new(),
            captured_env: None,
            async_ref_captures: BTreeMap::new(),
            async_field_captures: BTreeMap::new(),
            in_async: false,
            hint_env: HintEnv::new(),
            hint_target_gid: None,
            hint_inner_target_gid: None,
            hint_target_seed_types: BTreeMap::new(),
            hint_ctor_chain: Vec::new(),
            hint_partial_idx_ty: None,
            hint_partial_val_ty: None,
            hint_partial_array_len: None,
            hint_partial_tuple_slots: Vec::new(),
            hint_call_ret_tuple: None,
            pending_alias_target_rhs: None,
            hint_option_array_len: None,
            hint_prefer_slice: false,
            hint_prefer_int: false,
            in_pat_hint_scan: false,
            ctor_hint_depth: 0,
            closure_sig_infer_depth: 0,
            deref_active: Vec::new(),
            deferred_empty_vecs: BTreeMap::new(),
            layer_subscriber_hint: None,
            rechecking_deferred_block: false,
            deferred_recheck_closures: BTreeMap::new(),
            cur_local_block_span: Span::DUMMY,
            solved_call_hints: BTreeMap::new(),
        }
    }

    pub(super) fn alloc_local(
        &mut self,
        name: String,
        ty: TypeId,
        is_mut: bool,
        is_param: bool,
        span: Span,
    ) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name,
            ty,
            is_mut,
            is_param,
            span,
        });
        id
    }

    pub(super) fn bind_local(&mut self, name: String, id: LocalId) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, id);
        }
    }

    pub(super) fn lookup_local(&self, name: &str) -> Option<(LocalId, TypeId)> {
        for scope in self.scopes.iter().rev() {
            if let Some(&id) = scope.get(name) {
                return Some((id, self.locals[id.0 as usize].ty));
            }
        }
        None
    }

    fn lookup_local_const(&self, name: &str) -> Option<(ConstVal, TypeId)> {
        for scope in self.local_consts.iter().rev() {
            if let Some(cv) = scope.get(name) {
                return Some(cv.clone());
            }
        }
        None
    }

    fn push_scope(&mut self) {
        self.scopes.push(BTreeMap::new());
        self.local_consts.push(BTreeMap::new());
        self.local_const_restores.push(Vec::new());
        self.local_type_restores.push(Vec::new());
        self.local_fn_restores.push(Vec::new());
        self.local_extern_fn_restores.push(Vec::new());
        self.local_static_restores.push(Vec::new());
        self.local_submod_restores.push(Vec::new());
        self.local_mod_restores.push(None);
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
        self.local_consts.pop();
        if let Some(Some(saved_mod)) = self.local_mod_restores.pop() {
            self.sema.modules[self.mod_id] = saved_mod;
            self.sema
                .glob_sync_lens
                .retain(|&(m, _, _), _| m != self.mod_id);
        }
        if let Some(restores) = self.local_const_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(c) => {
                        self.sema.modules[self.mod_id].consts.insert(name, c);
                    }
                    None => {
                        self.sema.modules[self.mod_id].consts.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_type_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(tid) => {
                        self.sema.modules[self.mod_id].types.insert(name, tid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].types.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_fn_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(fid) => {
                        self.sema.modules[self.mod_id].fns.insert(name, fid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].fns.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_extern_fn_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(eid) => {
                        self.sema.modules[self.mod_id].extern_fns.insert(name, eid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].extern_fns.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_static_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(st) => {
                        self.sema.modules[self.mod_id].statics.insert(name, st);
                    }
                    None => {
                        self.sema.modules[self.mod_id].statics.remove(&name);
                    }
                }
            }
        }
        if let Some(restores) = self.local_submod_restores.pop() {
            for (name, prev) in restores.into_iter().rev() {
                match prev {
                    Some(mid) => {
                        self.sema.modules[self.mod_id].submodules.insert(name, mid);
                    }
                    None => {
                        self.sema.modules[self.mod_id].submodules.remove(&name);
                    }
                }
            }
        }
    }

    pub(super) fn check_block(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
    ) -> Result<HirBlock, RustError> {
        self.push_scope();
        let res = self.check_block_inner_ex(block, expected, None);
        self.pop_scope();
        res
    }

    pub(super) fn check_labeled_block(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
        labeled_loop_idx: usize,
    ) -> Result<HirBlock, RustError> {
        self.push_scope();
        let res = self.check_block_inner_ex(block, expected, Some(labeled_loop_idx));
        self.pop_scope();
        res
    }

    fn check_block_inner(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
    ) -> Result<HirBlock, RustError> {
        self.check_block_inner_ex(block, expected, None)
    }
}
