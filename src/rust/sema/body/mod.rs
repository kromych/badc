//! Function-body type checking, pattern resolution, control-flow desugaring
//! (`if let`, `while let`, `let ... else`, `for`), and HIR construction.

mod asm;
pub(super) mod ast_util;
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
    pub(super) partial_rpit_ret: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) rpit_sig: Option<RpitFnSig>,
    pub(super) rpit_iter_item: Option<TypeId>,
    pub(super) rpit_future_output: Option<TypeId>,
    pub(super) arg_future_output: Option<TypeId>,
    pub(super) expected_closure_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub(super) expected_closure_iter_item: Option<TypeId>,
    pub(super) rpit_inner_fn_sig: Option<(Vec<TypeId>, Option<TypeId>)>,
    pub(super) expected_closure_partial_ret: Option<(usize, TypeExpr, Option<SubstEnv>)>,
    pub(super) expected_partial_ty: Option<(usize, TypeExpr, Option<SubstEnv>)>,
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
    pub(super) hint_partial_idx_ty: Option<TypeId>,
    pub(super) hint_partial_val_ty: Option<TypeId>,
    pub(super) hint_partial_tuple_slots: Vec<Option<TypeId>>,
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
        let rpit_closure_hint = sig
            .rpit_sig
            .as_ref()
            .map(|r| (r.params.clone(), Some(r.ret)))
            .or_else(|| {
                if !is_rpit {
                    return None;
                }
                let TypeExpr {
                    kind: TypeExprKind::ImplTrait { bounds, .. },
                    ..
                } = pf.decl.ret.as_ref()?
                else {
                    return None;
                };
                self.sync_trait_impl_index();
                for tpath in bounds {
                    let Some(tid) = self.resolve_trait_path(tpath, pf.mod_id) else {
                        continue;
                    };
                    let idxs = self
                        .trait_impls_by_trait
                        .get(&tid)
                        .cloned()
                        .unwrap_or_default();
                    for idx in idxs {
                        let (imp_mod, imp_gens, imp_target) = {
                            let imp = &self.trait_impls[idx];
                            (
                                imp.mod_id,
                                imp.block.generics.clone(),
                                imp.block.target.clone(),
                            )
                        };
                        let TypeExprKind::Path { segs, args } = &imp_target.kind else {
                            continue;
                        };
                        if segs.len() != 1 || !args.is_empty() {
                            continue;
                        }
                        let Some(fb) = imp_gens.iter().find_map(|gp| match gp {
                            GenericParam::Type {
                                name,
                                fn_bound: Some(fb),
                                ..
                            } if name == &segs[0] => Some(fb),
                            _ => None,
                        }) else {
                            continue;
                        };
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
                        if !ok {
                            continue;
                        }
                        let ret_opt = match fb.ret.as_deref() {
                            None => Some(TY_UNIT),
                            Some(rte) => self.resolve_type(rte, imp_mod, None).ok(),
                        };
                        return Some((ps, ret_opt));
                    }
                }
                None
            });
        let rpit_inner_fn_sig = if is_rpit
            && rpit_closure_hint.is_none()
            && let Some(ret_te) = &pf.decl.ret
        {
            fn find_nested_impl_fn(te: &TypeExpr) -> Option<&FnBound> {
                match &te.kind {
                    TypeExprKind::ImplFn(fb) => Some(fb),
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
        let (rpit_iter_item, rpit_future_output) = if is_rpit && let Some(ret_te) = &pf.decl.ret {
            let impl_bounds_opt = match &ret_te.kind {
                TypeExprKind::ImplTrait { assoc_bounds, .. } => Some(assoc_bounds.as_slice()),
                TypeExprKind::Path { segs, args }
                    if matches!(segs.last().map(String::as_str), Some("Result" | "Option")) =>
                {
                    args.iter().find_map(|ga| match ga {
                        GenericArg::Type(TypeExpr {
                            kind: TypeExprKind::ImplTrait { assoc_bounds, .. },
                            ..
                        }) => Some(assoc_bounds.as_slice()),
                        _ => None,
                    })
                }
                _ => None,
            };
            if let Some(assoc_bounds) = impl_bounds_opt {
                if let Some(ref s) = pf.subst {
                    self.push_subst(s.clone());
                }
                let item = assoc_bounds.iter().find_map(|(_, aname, ate)| {
                    if aname == "Item" {
                        self.resolve_type(ate, pf.mod_id, pf.self_ty).ok()
                    } else {
                        None
                    }
                });
                let fut_out = assoc_bounds.iter().find_map(|(_, aname, ate)| {
                    if aname == "Output" {
                        self.resolve_type(ate, pf.mod_id, pf.self_ty).ok()
                    } else {
                        None
                    }
                });
                if pf.subst.is_some() {
                    self.pop_subst();
                }
                (item, fut_out)
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        let mut sig = sig;
        if is_rpit
            && let Some(item_ty) = rpit_iter_item
            && matches!(
                pf.decl.ret.as_ref().map(|r| &r.kind),
                Some(TypeExprKind::ImplTrait { .. })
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
                        ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } => {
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
                        ExprKind::Block { block, .. }
                        | ExprKind::Loop { body: block, .. }
                        | ExprKind::Async { body: block, .. } => block_calls_fn(block, target),
                        ExprKind::Closure { body, .. } => expr_calls_fn(body, target),
                        ExprKind::For { iter, body, .. } => {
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
                        ExprKind::IfLet {
                            scrutinee,
                            then_blk,
                            else_expr,
                            ..
                        } => {
                            expr_calls_fn(scrutinee, target)
                                || block_calls_fn(then_blk, target)
                                || else_expr
                                    .as_deref()
                                    .is_some_and(|e| expr_calls_fn(e, target))
                        }
                        ExprKind::While { cond, body, .. } => {
                            expr_calls_fn(cond, target) || block_calls_fn(body, target)
                        }
                        ExprKind::WhileLet {
                            scrutinee, body, ..
                        } => expr_calls_fn(scrutinee, target) || block_calls_fn(body, target),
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
                        StmtKind::Let { init, else_blk, .. } => {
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
                if let GenericParam::Type {
                    name,
                    trait_bounds,
                    trait_bound_args,
                    ..
                } = gp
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
                    if let GenericParam::Type {
                        name,
                        trait_bounds,
                        trait_bound_args,
                        ..
                    } = gp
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
                    if let TypeExprKind::ImplTrait {
                        bounds, bound_args, ..
                    } = &inner_ty.kind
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
                            if let GenericParam::Type {
                                name,
                                trait_bounds,
                                trait_bound_args,
                                ..
                            } = gp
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
                        if let GenericParam::Type {
                            name,
                            trait_bounds,
                            trait_bound_args,
                            ..
                        } = gp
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
                                            if let GenericParam::Type {
                                                default: Some(def_te),
                                                ..
                                            } = gp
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
            provisional_result_err: None,
            provisional_either_arm: None,
            closure_known_param_hints: Vec::new(),
            partial_rpit_ret,
            rpit_sig: sig.rpit_sig.clone(),
            rpit_iter_item,
            rpit_future_output,
            arg_future_output: None,
            expected_closure_sig: rpit_closure_hint.clone(),
            expected_closure_iter_item: None,
            rpit_inner_fn_sig,
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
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
            hint_partial_idx_ty: None,
            hint_partial_val_ty: None,
            hint_partial_tuple_slots: Vec::new(),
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
                            pat: hpat,
                            init: Some(HirExpr {
                                kind: HirExprKind::Local(lid),
                                ty: pty,
                                span: *span,
                            }),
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
                bc.locals.truncate(params_locals_len);
                bc.scopes = saved_scopes;
                bc.uninit_locals.clear();
                bc.loops.clear();
                bc.deferred_empty_vecs.clear();
                bc.hint_env = HintEnv::new();
                bc.is_inferring_ret = false;
                bc.rpit_needs_recheck = false;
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
            partial_rpit_ret: None,
            rpit_sig: None,
            rpit_iter_item: None,
            rpit_future_output: None,
            arg_future_output: None,
            expected_closure_sig: None,
            expected_closure_iter_item: None,
            rpit_inner_fn_sig: None,
            expected_closure_partial_ret: None,
            expected_partial_ty: None,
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
            hint_partial_idx_ty: None,
            hint_partial_val_ty: None,
            hint_partial_tuple_slots: Vec::new(),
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

    fn check_block_inner_ex(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
        labeled_loop_idx: Option<usize>,
    ) -> Result<HirBlock, RustError> {
        // Pre-pass block-scoped items (in declaration-friendly order) so local `fn`,
        // `struct`, `enum`, `const`, `static`, `type`, `mod`, `use` are visible across
        // the entire block even when defined after their first use.
        let has_items = block
            .stmts
            .iter()
            .any(|s| matches!(s.kind, StmtKind::Item(_)));
        let block_wl_start = self.sema.mono_worklist.len();
        if has_items {
            self.prepass_local_items(block)?;
        }
        let mut stmts = Vec::with_capacity(block.stmts.len());
        type DeferredVecEntry = (LocalId, usize, usize, usize, BTreeMap<String, LocalId>);
        let mut block_deferred_vecs: Vec<DeferredVecEntry> = Vec::new();
        type PtbhUndoEntry = (String, Option<Vec<(TraitId, Vec<TypeId>)>>);
        let mut ptbh_undo: Vec<PtbhUndoEntry> = Vec::new();
        let block_closure_ret_hints = self.infer_block_closure_array_ret_hints(&block.stmts);
        let mut start_stmt_idx = 0usize;
        let mut did_recheck = false;
        let (tail, ty) = 'recheck_block: loop {
            let mut diverged = false;
            let iter_start = start_stmt_idx;
            for stmt_idx in iter_start..block.stmts.len() {
                let st = &block.stmts[stmt_idx];
                match &st.kind {
                    StmtKind::Let {
                        pat,
                        ty,
                        init,
                        else_blk,
                    } => {
                        let cleaned_ty = ty.as_ref().map(|t| {
                            if super::type_expr_has_impl_trait(t) {
                                super::strip_impl_trait_to_infer(t)
                            } else {
                                t.clone()
                            }
                        });
                        let partial_ann = cleaned_ty.as_ref().filter(|t| type_expr_has_infer(t));
                        let mut ann_ty = match &cleaned_ty {
                            Some(t) if !type_expr_has_infer(t) => {
                                Some(self.sema.resolve_type(t, self.mod_id, self.self_ty)?)
                            }
                            _ => None,
                        };
                        let mut closure_sig_hint: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                        let mut hint_ty: Option<TypeId> = None;
                        let mut iter_item_hint: Option<TypeId> = None;
                        if ann_ty.is_none() && init.is_none() {
                            let rem = &block.stmts[stmt_idx + 1..];
                            let prev_tgid = self.hint_target_gid;
                            if let Some(TypeExpr {
                                kind: TypeExprKind::Path { segs, .. },
                                ..
                            }) = partial_ann
                                && let Some(gid) =
                                    self.sema.resolve_generic_type_path(segs, self.mod_id)
                            {
                                self.hint_target_gid = Some(self.unwrap_generic_type_alias(gid));
                            }
                            ann_ty = self
                                .infer_uninit_pat_ty(pat, rem, block.tail.as_deref(), expected)
                                .filter(|&t| {
                                    !matches!(
                                        self.sema.types.get(t),
                                        TypeKind::Slice(_) | TypeKind::Str
                                    )
                                });
                            self.hint_target_gid = prev_tgid;
                        } else if ann_ty.is_none()
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                        {
                            let rem = &block.stmts[stmt_idx + 1..];
                            if let Some(ie) = init {
                                let closure_all_params_typed = match &ie.kind {
                                    ExprKind::Closure { params, .. } => params.iter().all(|cp| {
                                        cp.ty.as_ref().is_some_and(|te| !type_expr_has_infer(te))
                                    }),
                                    _ => false,
                                };
                                let closure_body_needs_hint = match &ie.kind {
                                    ExprKind::Closure { ret, body, .. } => {
                                        let tail_local_needs_hint = match &body.kind {
                                            ExprKind::Block { block: cb, .. } => {
                                                cb.tail.as_deref().is_some_and(|t| {
                                                    if let ExprKind::Path {
                                                        segs,
                                                        parent_ty_args,
                                                        ty_args,
                                                    } = &t.kind
                                                        && segs.len() == 1
                                                        && parent_ty_args.is_empty()
                                                        && ty_args.is_empty()
                                                    {
                                                        let tname = &segs[0];
                                                        cb.stmts.iter().any(|s| {
                                                            matches!(
                                                                &s.kind,
                                                                StmtKind::Let { pat, ty: None, init: Some(ini), .. }
                                                                    if ast_util::pat_binds_name(pat, tname)
                                                                        && expr_needs_inference_hint(ini)
                                                            )
                                                        })
                                                    } else {
                                                        false
                                                    }
                                                })
                                            }
                                            _ => false,
                                        };
                                        ret.as_ref().is_none_or(|r| type_expr_has_infer(r))
                                            && (expr_needs_inference_hint(body)
                                                || self.expr_has_unbound_generic_ret(body)
                                                || tail_local_needs_hint)
                                    }
                                    _ => true,
                                };
                                let init_contains_untyped_closure = {
                                    fn has_uc(e: &Expr) -> bool {
                                        match &e.kind {
                                            ExprKind::Closure { params, .. } => {
                                                params.iter().any(|cp| {
                                                    cp.ty.as_ref().is_none_or(type_expr_has_infer)
                                                })
                                            }
                                            ExprKind::Call { args, .. } => args.iter().any(has_uc),
                                            ExprKind::Block { block, .. } => {
                                                block.tail.as_deref().is_some_and(has_uc)
                                            }
                                            ExprKind::If {
                                                then_blk,
                                                else_expr,
                                                ..
                                            }
                                            | ExprKind::IfLet {
                                                then_blk,
                                                else_expr,
                                                ..
                                            } => {
                                                then_blk.tail.as_deref().is_some_and(has_uc)
                                                    || else_expr.as_deref().is_some_and(has_uc)
                                            }
                                            ExprKind::Match { arms, .. } => {
                                                arms.iter().any(|a| has_uc(&a.body))
                                            }
                                            _ => false,
                                        }
                                    }
                                    has_uc(ie)
                                };
                                if (expr_is_closure_like(ie)
                                    && (!closure_all_params_typed || closure_body_needs_hint))
                                    || init_contains_untyped_closure
                                    || self.expr_has_unbound_generic_ret(ie)
                                    || matches!(
                                        &ie.kind,
                                        ExprKind::Path { segs, ty_args, .. }
                                            if segs.len() >= 2 && ty_args.is_empty()
                                    )
                                {
                                    let prev_ckph =
                                        core::mem::take(&mut self.closure_known_param_hints);
                                    if let ExprKind::Closure {
                                        params: cparams, ..
                                    } = &ie.kind
                                    {
                                        self.closure_known_param_hints = cparams
                                            .iter()
                                            .map(|cp| {
                                                cp.ty
                                                    .as_ref()
                                                    .filter(|te| !type_expr_has_infer(te))
                                                    .and_then(|te| {
                                                        self.sema
                                                            .resolve_type(
                                                                te,
                                                                self.mod_id,
                                                                self.self_ty,
                                                            )
                                                            .ok()
                                                    })
                                            })
                                            .collect();
                                    }
                                    closure_sig_hint = self.infer_closure_sig_hint(
                                        name,
                                        rem,
                                        block.tail.as_deref(),
                                        expected,
                                    );
                                    self.closure_known_param_hints = prev_ckph;
                                    if closure_sig_hint.is_none()
                                        && let Some(ht) = self.infer_local_hint(
                                            name,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        )
                                        && let TypeKind::FnPtr(fp) = self.sema.types.get(ht).clone()
                                    {
                                        closure_sig_hint = Some((fp.params, Some(fp.ret)));
                                    }
                                    if !closure_body_needs_hint
                                        && let Some((ps, _)) = closure_sig_hint
                                    {
                                        closure_sig_hint = Some((ps, None));
                                    }
                                }
                                if closure_sig_hint.as_ref().is_none_or(|(_, r)| r.is_none())
                                    && expr_is_closure_like(ie)
                                    && let Some(&cr) = block_closure_ret_hints.get(name)
                                {
                                    let ps = closure_sig_hint.map(|(p, _)| p).unwrap_or_default();
                                    closure_sig_hint = Some((ps, Some(cr)));
                                }
                                if closure_sig_hint.as_ref().is_none_or(|(_, r)| r.is_none())
                                    && let ExprKind::Closure {
                                        params: cparams,
                                        ret: None,
                                        body: cbody,
                                        ..
                                    } = &ie.kind
                                    && cparams.is_empty()
                                    && let Some(opt_ret) = self
                                        .infer_zero_arg_closure_opt_tuple_ret(
                                            name,
                                            cbody,
                                            rem,
                                            block.tail.as_deref(),
                                            ie.span,
                                        )
                                {
                                    closure_sig_hint = Some((Vec::new(), Some(opt_ret)));
                                }
                                if name == "__vec_val"
                                    && let Some(et) = expected
                                        .filter(|_| {
                                            block
                                                .tail
                                                .as_deref()
                                                .is_some_and(|t| is_var_path(t, "__vec_buf"))
                                        })
                                        .and_then(|t| self.sema.vec_elem_ty(t))
                                        .or_else(|| {
                                            self.lookup_local("__vec_buf")
                                                .and_then(|(_, vty)| self.sema.vec_elem_ty(vty))
                                        })
                                {
                                    hint_ty = Some(et);
                                } else if let ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    ty_args,
                                    args,
                                } = &ie.kind
                                    && method == "into"
                                    && ty_args.is_empty()
                                    && args.is_empty()
                                    && let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args: pty_args,
                                    } = &receiver.kind
                                    && segs.len() == 1
                                    && parent_ty_args.is_empty()
                                    && pty_args.is_empty()
                                    && let Some(&into_target) = self.param_into_hints.get(&segs[0])
                                {
                                    hint_ty = Some(into_target);
                                } else if !self.expr_is_concrete_non_generic(ie)
                                    && (expr_needs_inference_hint(ie)
                                        || self.expr_has_unbound_generic_ret(ie)
                                        || self.expr_branches_have_unbound_generic(ie))
                                    || matches!(
                                        &ie.kind,
                                        ExprKind::StructLit { path, ty_args, .. }
                                            if ty_args.is_empty()
                                                && self
                                                    .sema
                                                    .resolve_generic_type_path(path, self.mod_id)
                                                    .is_some()
                                    )
                                    || matches!(
                                        &ie.kind,
                                        ExprKind::Field {
                                            base,
                                            field: FieldName::Named(fnm),
                                        } if fnm == "await" && matches!(base.kind, ExprKind::Async { .. })
                                    )
                                    || matches!(
                                        &ie.kind,
                                        ExprKind::Call { callee, args }
                                            if args.is_empty()
                                                && matches!(
                                                    callee.kind,
                                                    ExprKind::Closure { ret: None, .. }
                                                )
                                    )
                                    || (!self.sema.subst_stack.is_empty()
                                        && matches!(
                                            &ie.kind,
                                            ExprKind::MethodCall { method, args, .. }
                                                if method == "clone" && args.is_empty()
                                        ))
                                {
                                    let init_mc = {
                                        let mut cur = ie;
                                        while let ExprKind::Block { block: b, .. } = &cur.kind {
                                            if b.stmts.is_empty()
                                                && let Some(t) = b.tail.as_deref()
                                            {
                                                cur = t;
                                            } else {
                                                break;
                                            }
                                        }
                                        match &cur.kind {
                                            ExprKind::MethodCall {
                                                receiver: mc_recv,
                                                method: mc_method,
                                                ty_args: mc_targs,
                                                ..
                                            } if mc_targs.is_empty() => {
                                                Some((mc_recv.as_ref(), mc_method.as_str()))
                                            }
                                            _ => None,
                                        }
                                    };
                                    let assoc_chain_hint =
                                        init_mc.and_then(|(mc_recv, mc_method)| {
                                            self.infer_method_ret_from_next_call_assoc_bounds(
                                                name,
                                                mc_recv,
                                                mc_method,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                            )
                                        });
                                    if let Some(ach) = assoc_chain_hint {
                                        hint_ty = Some(ach);
                                    }
                                    let if_has_concrete_vec_then = matches!(
                                        &ie.kind,
                                        ExprKind::If {
                                            then_blk,
                                            else_expr: Some(_),
                                            ..
                                        } if then_blk.tail.as_deref().is_some_and(|t| {
                                            matches!(
                                                &t.kind,
                                                ExprKind::Block { block: vb, .. }
                                                    if vb.stmts.len() >= 2
                                                        && vb.tail.as_deref().is_some_and(|vt| {
                                                            is_var_path(vt, "__v")
                                                                || is_var_path(vt, "__vec_lit")
                                                                || is_var_path(vt, "__vec_buf")
                                                        })
                                                        && vb.stmts[1..].iter().any(|st| {
                                                            matches!(
                                                                &st.kind,
                                                                StmtKind::Expr {
                                                                    expr: Expr {
                                                                        kind: ExprKind::MethodCall {
                                                                            method,
                                                                            args,
                                                                            ..
                                                                        },
                                                                        ..
                                                                    },
                                                                    ..
                                                                } if method == "push"
                                                                    && args.len() == 1
                                                                    && !expr_needs_inference_hint(&args[0])
                                                                    && !ast_util::expr_has_untyped_num_lit(&args[0])
                                                            )
                                                        })
                                            )
                                        })
                                    );
                                    let match_has_concrete_nominal_arms = if let ExprKind::Match {
                                        arms,
                                        ..
                                    } = &ie.kind
                                        && !arms.is_empty()
                                    {
                                        fn arm_div(e: &Expr) -> bool {
                                            match &e.kind {
                                                ExprKind::Return { .. }
                                                | ExprKind::Break { value: None, .. }
                                                | ExprKind::Continue { .. } => true,
                                                ExprKind::Try(inner) => matches!(
                                                    &inner.kind,
                                                    ExprKind::Call { callee, .. }
                                                        if matches!(
                                                            &callee.kind,
                                                            ExprKind::Path { segs, .. }
                                                                if segs.last().map(String::as_str) == Some("Err")
                                                        )
                                                ),
                                                ExprKind::Block { block, .. } => {
                                                    if let Some(t) = block.tail.as_deref() {
                                                        arm_div(t)
                                                    } else {
                                                        block.stmts.last().is_some_and(|st| {
                                                            matches!(
                                                                &st.kind,
                                                                StmtKind::Expr { expr, .. }
                                                                    if arm_div(expr)
                                                            )
                                                        })
                                                    }
                                                }
                                                _ => false,
                                            }
                                        }
                                        let mut common_ty: Option<TypeId> = None;
                                        let mut all_ok = true;
                                        for arm in arms {
                                            if arm_div(&arm.body) {
                                                continue;
                                            }
                                            if let Some(at) =
                                                self.quick_infer_expr_ty_ex(&arm.body, false)
                                                && !self.sema.mono_type_origin.contains_key(&at)
                                                && matches!(
                                                    self.sema.types.get(at),
                                                    TypeKind::Struct(_) | TypeKind::Enum(_)
                                                )
                                                && common_ty.is_none_or(|ct| ct == at)
                                            {
                                                common_ty = Some(at);
                                            } else {
                                                all_ok = false;
                                                break;
                                            }
                                        }
                                        all_ok && common_ty.is_some()
                                    } else {
                                        false
                                    };
                                    let direct_concrete_prim_vec = matches!(
                                        &ie.kind,
                                        ExprKind::Block { block: vb, .. }
                                            if vb.stmts.len() >= 2
                                                && vb.tail.as_deref().is_some_and(|vt| {
                                                    is_var_path(vt, "__v")
                                                        || is_var_path(vt, "__vec_lit")
                                                        || is_var_path(vt, "__vec_buf")
                                                })
                                                && vb.stmts[1..].iter().any(|st| {
                                                    matches!(
                                                        &st.kind,
                                                        StmtKind::Expr {
                                                            expr: Expr {
                                                                kind: ExprKind::MethodCall {
                                                                    method,
                                                                    args,
                                                                    ..
                                                                },
                                                                ..
                                                            },
                                                            ..
                                                        } if method == "push"
                                                            && args.len() == 1
                                                            && !expr_needs_inference_hint(&args[0])
                                                            && !is_untyped_int_expr(&args[0])
                                                            && !is_untyped_float_expr(&args[0])
                                                            && self
                                                                .quick_infer_expr_ty_ex(&args[0], false)
                                                                .is_some_and(|et| {
                                                                    self.sema.types.is_int(et)
                                                                        || self.sema.types.is_float(et)
                                                                        || et == TY_BOOL
                                                                        || et == TY_CHAR
                                                                })
                                                    )
                                                })
                                    );
                                    let skip_local_hint = if_has_concrete_vec_then
                                        || direct_concrete_prim_vec
                                        || match_has_concrete_nominal_arms;
                                    let hint = if hint_ty.is_some() || skip_local_hint {
                                        None
                                    } else {
                                        let prev_tgid_ctor = self.hint_target_gid;
                                        let prev_idx_ty = self.hint_partial_idx_ty;
                                        let prev_val_ty = self.hint_partial_val_ty;
                                        self.hint_partial_idx_ty = None;
                                        self.hint_partial_val_ty = None;
                                        if let Some(pt) = partial_ann
                                            && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                                            && let Some(raw_g) = self
                                                .sema
                                                .resolve_generic_type_path(segs, self.mod_id)
                                        {
                                            let gid = self.unwrap_generic_type_alias(raw_g);
                                            self.hint_target_gid = if self.sema.generic_types
                                                [raw_g.0 as usize]
                                                .generics
                                                .len()
                                                < self.sema.generic_types[gid.0 as usize]
                                                    .generics
                                                    .len()
                                            {
                                                Some(raw_g)
                                            } else {
                                                Some(gid)
                                            };
                                            if let Some(GenericArg::Type(idx_te)) = pa.first()
                                                && !type_expr_has_infer(idx_te)
                                                && let Ok(it) = self.sema.resolve_type(
                                                    idx_te,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                            {
                                                self.hint_partial_idx_ty = Some(it);
                                            }
                                            if let Some(GenericArg::Type(val_te)) = pa.get(1)
                                                && !type_expr_has_infer(val_te)
                                                && let Ok(vt) = self.sema.resolve_type(
                                                    val_te,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                            {
                                                self.hint_partial_val_ty = Some(vt);
                                            }
                                        }
                                        let r = self
                                            .infer_collection_ctor_hint(
                                                name,
                                                ie,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                                false,
                                            )
                                            .filter(|&ht| !self.sema.types.is_unsized(ht));
                                        self.hint_partial_idx_ty = prev_idx_ty;
                                        self.hint_partial_val_ty = prev_val_ty;
                                        self.hint_target_gid = prev_tgid_ctor;
                                        r
                                    };
                                    let hint = hint.or_else(|| {
                                    if hint_ty.is_some() || skip_local_hint {
                                        return None;
                                    }
                                    let prev_tgid = self.hint_target_gid;
                                        let mut inner_ie = ie;
                                        let mut peeled_unwrap = false;
                                        loop {
                                            match &inner_ie.kind {
                                                ExprKind::MethodCall {
                                                    receiver, method, ..
                                                } if matches!(
                                                    method.as_str(),
                                                    "unwrap"
                                                        | "expect"
                                                        | "map_err"
                                                        | "context"
                                                        | "with_context"
                                                        | "read_error"
                                                ) =>
                                                {
                                                    if matches!(method.as_str(), "unwrap" | "expect") {
                                                        peeled_unwrap = true;
                                                    }
                                                    inner_ie = receiver.as_ref();
                                                }
                                                ExprKind::Try(inner) => {
                                                    peeled_unwrap = true;
                                                    inner_ie = inner.as_ref();
                                                }
                                                ExprKind::Block { block: b, .. }
                                                    if b.stmts.is_empty()
                                                        && let Some(t) = b.tail.as_deref() =>
                                                {
                                                    inner_ie = t;
                                                }
                                                _ => break,
                                            }
                                        }
                                        self.hint_target_gid = partial_ann
                                            .and_then(|pt| match &pt.kind {
                                                TypeExprKind::Path { segs, .. } => self
                                                    .sema
                                                    .resolve_generic_type_path(segs, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g)),
                                                _ => None,
                                            })
                                            .or_else(|| match &inner_ie.kind {
                                            ExprKind::MethodCall {
                                                method,
                                                ty_args,
                                                ..
                                            } if matches!(method.as_str(), "collect" | "try_collect")
                                                && ty_args.len() == 1
                                                && let GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Path { segs, args },
                                                    ..
                                                }) = &ty_args[0] =>
                                            {
                                                let gid = self
                                                    .sema
                                                    .resolve_generic_type_path(segs, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))?;
                                                if method == "try_collect" {
                                                    Some(gid)
                                                } else if peeled_unwrap
                                                    && (Some(gid) == self.sema.core_result_gid()
                                                        || Some(gid) == self.sema.core_option_gid())
                                                    && let Some(GenericArg::Type(TypeExpr {
                                                        kind: TypeExprKind::Path { segs: isegs, .. },
                                                        ..
                                                    })) = args.first()
                                                {
                                                    self.sema
                                                        .resolve_generic_type_path(isegs, self.mod_id)
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                } else if !peeled_unwrap {
                                                    Some(gid)
                                                } else {
                                                    None
                                                }
                                            }
                                            ExprKind::MethodCall {
                                                receiver,
                                                method,
                                                ..
                                            } if matches!(
                                                method.as_str(),
                                                "map" | "and_then" | "or_else" | "filter"
                                            ) && {
                                                let mut root = receiver.as_ref();
                                                while let ExprKind::MethodCall {
                                                    receiver: r2,
                                                    method: m2,
                                                    ..
                                                } = &root.kind
                                                {
                                                    if matches!(
                                                        m2.as_str(),
                                                        "map"
                                                            | "and_then"
                                                            | "or_else"
                                                            | "filter"
                                                            | "as_ref"
                                                            | "as_mut"
                                                            | "copied"
                                                            | "cloned"
                                                    ) {
                                                        root = r2.as_ref();
                                                    } else {
                                                        break;
                                                    }
                                                }
                                                self.quick_infer_expr_ty(root)
                                                    .and_then(|rt| self.sema.mono_type_origin.get(&rt))
                                                    .is_some_and(|(og, _)| {
                                                        Some(*og) == self.sema.core_option_gid()
                                                    })
                                            } =>
                                            {
                                                self.sema.core_option_gid()
                                            }
                                            ExprKind::Call { callee, .. } => match &callee.kind {
                                                ExprKind::Path {
                                                    segs,
                                                    parent_ty_args,
                                                    ..
                                                } if segs.len() >= 2
                                                    && (parent_ty_args.is_empty()
                                                        || parent_ty_args.iter().any(|ga| {
                                                            matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                        })) =>
                                                {
                                                    let peeled_unwrap = !core::ptr::eq(inner_ie, ie);
                                                    self.sema
                                                        .resolve_generic_type_path(
                                                            &segs[..segs.len() - 1],
                                                            self.mod_id,
                                                        )
                                                        .and_then(|raw_g| {
                                                            let gid = self
                                                                .unwrap_generic_type_alias(raw_g);
                                                            let pref_gid = if self
                                                                .sema
                                                                .generic_types[raw_g.0 as usize]
                                                                .generics
                                                                .len()
                                                                < self
                                                                    .sema
                                                                    .generic_types[gid.0 as usize]
                                                                    .generics
                                                                    .len()
                                                            {
                                                                raw_g
                                                            } else {
                                                                gid
                                                            };
                                                            let fn_name = segs.last().unwrap();
                                                            let ret_info: Option<(TypeExpr, usize)> = self
                                                                .sema
                                                                .find_generic_impl_for_type_template(gid, fn_name)
                                                                .and_then(|(_, imp, fdecl, _)| {
                                                                    Some((fdecl.ret?, imp.mod_id))
                                                                })
                                                                .or_else(|| {
                                                                    self.sema.sync_trait_impl_index();
                                                                    let cands = self
                                                                        .sema
                                                                        .trait_impl_by_generic_target
                                                                        .get(&(gid, fn_name.clone()))?;
                                                                    if cands.len() == 1 {
                                                                        let imp = &self.sema.trait_impls[cands[0]];
                                                                        let (fdecl, _, fn_mod, _) = self
                                                                            .sema
                                                                            .lookup_trait_impl_or_default_method(
                                                                                imp, fn_name,
                                                                            )?;
                                                                        Some((fdecl.ret?, fn_mod))
                                                                    } else {
                                                                        None
                                                                    }
                                                                });
                                                            if let Some((mut ret_te, rmod)) = ret_info {
                                                                if peeled_unwrap
                                                                    && let TypeExprKind::Path {
                                                                        segs: rsegs,
                                                                        args: rargs,
                                                                    } = &ret_te.kind
                                                                    && matches!(
                                                                        rsegs.last().map(String::as_str),
                                                                        Some("Result" | "Option")
                                                                    )
                                                                    && let Some(GenericArg::Type(ok_te)) =
                                                                        rargs.first()
                                                                {
                                                                    ret_te = ok_te.clone();
                                                                }
                                                                if let TypeExprKind::Path {
                                                                    segs: rsegs,
                                                                    ..
                                                                } = &ret_te.kind
                                                                {
                                                                    if rsegs.as_slice() == ["Self"] {
                                                                        return Some(pref_gid);
                                                                    }
                                                                    return self
                                                                        .sema
                                                                        .resolve_generic_type_path(rsegs, rmod)
                                                                        .map(|rg| {
                                                                            let u = self.unwrap_generic_type_alias(rg);
                                                                            if u == gid { pref_gid } else { u }
                                                                        });
                                                                }
                                                                return None;
                                                            }
                                                            Some(pref_gid)
                                                        })
                                                }
                                                ExprKind::Path { segs, ty_args, .. }
                                                    if ty_args.is_empty()
                                                        || ty_args.iter().any(|ga| {
                                                            matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                        }) =>
                                                {
                                                    self.sema
                                                        .resolve_generic_type_path(
                                                            segs,
                                                            self.mod_id,
                                                        )
                                                        .or_else(|| {
                                                            self.sema
                                                                .resolve_generic_enum_variant_path(
                                                                    segs,
                                                                    self.mod_id,
                                                                )
                                                                .map(|(g, _)| g)
                                                        })
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                }
                                                _ => None,
                                            },
                                            ExprKind::StructLit { path, ty_args, .. }
                                                if ty_args.is_empty()
                                                    || ty_args.iter().any(|ga| {
                                                        matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                                    }) =>
                                            {
                                                self.sema
                                                    .resolve_generic_type_path(path, self.mod_id)
                                                    .map(|g| self.unwrap_generic_type_alias(g))
                                            }
                                            ExprKind::Match { arms, .. } => {
                                                let mut common_gid: Option<GenericTypeId> = None;
                                                let mut all_matched = !arms.is_empty();
                                                for arm in arms {
                                                    let mut tail = &arm.body;
                                                    while let ExprKind::Block { block, .. } = &tail.kind {
                                                        if let Some(t) = block.tail.as_deref() {
                                                            tail = t;
                                                        } else {
                                                            break;
                                                        }
                                                    }
                                                    let arm_gid = match &tail.kind {
                                                        ExprKind::Path { segs, .. } => self
                                                            .sema
                                                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                                                            .map(|(g, _)| g),
                                                        ExprKind::Call { callee, .. } => match &callee.kind {
                                                            ExprKind::Path { segs, .. } => self
                                                                .sema
                                                                .resolve_generic_enum_variant_path(segs, self.mod_id)
                                                                .map(|(g, _)| g),
                                                            _ => None,
                                                        },
                                                        _ => None,
                                                    };
                                                    if let Some(g) = arm_gid {
                                                        if common_gid.is_none_or(|cg| cg == g) {
                                                            common_gid = Some(g);
                                                        } else {
                                                            all_matched = false;
                                                            break;
                                                        }
                                                    } else if !matches!(
                                                        tail.kind,
                                                        ExprKind::Return { .. }
                                                            | ExprKind::Break { .. }
                                                            | ExprKind::Continue { .. }
                                                    ) {
                                                        all_matched = false;
                                                        break;
                                                    }
                                                }
                                                if all_matched && common_gid.is_some() {
                                                    common_gid
                                                } else {
                                                    let rname = arms.iter().find_map(|arm| {
                                                        let mut tail = &arm.body;
                                                        while let ExprKind::Block { block: b, .. } =
                                                            &tail.kind
                                                        {
                                                            if let Some(t) = b.tail.as_deref() {
                                                                tail = t;
                                                            } else {
                                                                break;
                                                            }
                                                        }
                                                        if let ExprKind::Range {
                                                            start,
                                                            end,
                                                            inclusive,
                                                        } = &tail.kind
                                                        {
                                                            match (
                                                                start.is_some(),
                                                                end.is_some(),
                                                                *inclusive,
                                                            ) {
                                                                (true, true, true) => {
                                                                    Some("RangeInclusive")
                                                                }
                                                                (true, true, false) => {
                                                                    Some("Range")
                                                                }
                                                                (true, false, false) => {
                                                                    Some("RangeFrom")
                                                                }
                                                                (false, true, true) => {
                                                                    Some("RangeToInclusive")
                                                                }
                                                                (false, true, false) => {
                                                                    Some("RangeTo")
                                                                }
                                                                _ => None,
                                                            }
                                                        } else {
                                                            None
                                                        }
                                                    });
                                                    rname.and_then(|rn| {
                                                        let cm = self.sema.core_mod_id?;
                                                        let &ops_mod = self.sema.modules[cm]
                                                            .submodules
                                                            .get("ops")?;
                                                        self.sema.modules[ops_mod]
                                                            .generic_types
                                                            .get(rn)
                                                            .copied()
                                                    })
                                                }
                                            }
                                            ExprKind::If { then_blk, .. }
                                            | ExprKind::IfLet { then_blk, .. } => {
                                                let mut tail = then_blk.tail.as_deref();
                                                while let Some(Expr {
                                                    kind: ExprKind::Block { block: b, .. },
                                                    ..
                                                }) = tail
                                                {
                                                    tail = b.tail.as_deref();
                                                }
                                                tail.and_then(|t| match &t.kind {
                                                    ExprKind::Path { segs, .. } => self
                                                        .sema
                                                        .resolve_generic_enum_variant_path(
                                                            segs,
                                                            self.mod_id,
                                                        )
                                                        .map(|(g, _)| g),
                                                    ExprKind::Call { callee, .. } => {
                                                        match &callee.kind {
                                                            ExprKind::Path { segs, .. } => self
                                                                .sema
                                                                .resolve_generic_enum_variant_path(
                                                                    segs,
                                                                    self.mod_id,
                                                                )
                                                                .map(|(g, _)| g),
                                                            _ => None,
                                                        }
                                                    }
                                                    _ => None,
                                                })
                                            }
                                            ExprKind::MethodCall {
                                                receiver,
                                                method,
                                                ..
                                            } => {
                                                let mut chain: Vec<(&Expr, &str)> = vec![(receiver.as_ref(), method.as_str())];
                                                let mut cur_r = receiver.as_ref();
                                                while let ExprKind::MethodCall {
                                                    receiver: r2,
                                                    method: m2,
                                                    ..
                                                } = &cur_r.kind
                                                {
                                                    chain.push((r2.as_ref(), m2.as_str()));
                                                    cur_r = r2.as_ref();
                                                }
                                                let mut found_gid: Option<GenericTypeId> = None;
                                                for (idx_c, &(r_expr, m_name)) in chain.iter().enumerate() {
                                                    if let Some(rty_raw) = self.quick_infer_expr_ty(r_expr) {
                                                        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                                                        if let Some((_, _, fdecl, _, imp_mod, _)) =
                                                            self.sema.find_generic_impl_method(rty, m_name)
                                                            && let Some(ret_te) = fdecl.ret.as_ref()
                                                            && let TypeExprKind::Path { segs, .. } = &ret_te.kind
                                                        {
                                                            let base_gid = if segs.as_slice() == ["Self"] {
                                                                self.sema.mono_type_origin.get(&rty).map(|(g, _)| *g)
                                                            } else {
                                                                let raw_g = self
                                                                    .sema
                                                                    .resolve_generic_type_path(segs, imp_mod)
                                                                    .map(|g| self.unwrap_generic_type_alias(g));
                                                                if peeled_unwrap
                                                                    && raw_g.is_some_and(|g| {
                                                                        Some(g) == self.sema.core_result_gid()
                                                                            || Some(g) == self.sema.core_option_gid()
                                                                    })
                                                                {
                                                                    let (_, exp_ret) = self
                                                                        .expand_type_alias_for_unify(
                                                                            imp_mod,
                                                                            ret_te.clone(),
                                                                        );
                                                                    if let TypeExprKind::Path {
                                                                        args: rargs,
                                                                        ..
                                                                    } = &exp_ret.kind
                                                                        && let Some(GenericArg::Type(
                                                                            TypeExpr {
                                                                                kind:
                                                                                    TypeExprKind::Path {
                                                                                        segs: ok_segs,
                                                                                        ..
                                                                                    },
                                                                                ..
                                                                            },
                                                                        )) = rargs.first()
                                                                    {
                                                                        self.sema
                                                                            .resolve_generic_type_path(
                                                                                ok_segs, imp_mod,
                                                                            )
                                                                            .map(|g| {
                                                                                self.unwrap_generic_type_alias(g)
                                                                            })
                                                                    } else {
                                                                        None
                                                                    }
                                                                } else {
                                                                    raw_g
                                                                }
                                                            };
                                                            if let Some(mut g) = base_gid {
                                                                // Verify outer chained calls return `Self` on `g`.
                                                                let mut chain_ok = true;
                                                                for &(_, outer_m) in chain[..idx_c].iter().rev() {
                                                                    if let Some((_, _, ofdecl, _)) =
                                                                        self.sema.find_generic_impl_for_type_template(g, outer_m)
                                                                        && let Some(oret) = ofdecl.ret.as_ref()
                                                                        && let TypeExprKind::Path { segs: osegs, .. } = &oret.kind
                                                                        && osegs.as_slice() == ["Self"]
                                                                    {
                                                                        continue;
                                                                    }
                                                                    chain_ok = false;
                                                                    break;
                                                                }
                                                                if chain_ok {
                                                                    let _ = &mut g;
                                                                    found_gid = Some(g);
                                                                }
                                                            }
                                                        }
                                                        break;
                                                    }
                                                }
                                                found_gid
                                            }
                                            _ => None,
                                        })
                                        .or_else(|| {
                                                fn find_range_name(e: &Expr) -> Option<&'static str> {
                                                    match &e.kind {
                                                        ExprKind::Range {
                                                            start,
                                                            end,
                                                            inclusive,
                                                        } => match (start.is_some(), end.is_some(), *inclusive) {
                                                            (true, true, true) => Some("RangeInclusive"),
                                                            (true, true, false) => Some("Range"),
                                                            (true, false, false) => Some("RangeFrom"),
                                                            (false, true, true) => Some("RangeToInclusive"),
                                                            (false, true, false) => Some("RangeTo"),
                                                            _ => None,
                                                        },
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref().and_then(find_range_name)
                                                        }
                                                        ExprKind::If {
                                                            then_blk,
                                                            else_expr,
                                                            ..
                                                        } => then_blk
                                                            .tail
                                                            .as_deref()
                                                            .and_then(find_range_name)
                                                            .or_else(|| {
                                                                else_expr
                                                                    .as_deref()
                                                                    .and_then(find_range_name)
                                                            }),
                                                        _ => None,
                                                    }
                                                }
                                                find_range_name(inner_ie)
                                                    .and_then(|rname| {
                                                        let cm = self.sema.core_mod_id?;
                                                        let &ops_mod = self.sema.modules[cm]
                                                            .submodules
                                                            .get("ops")?;
                                                        self.sema.modules[ops_mod]
                                                            .generic_types
                                                            .get(rname)
                                                            .copied()
                                                    })
                                                    .or_else(|| {
                                                        fn is_option_init(e: &Expr) -> bool {
                                                            match &e.kind {
                                                                ExprKind::Path {
                                                                    segs,
                                                                    parent_ty_args,
                                                                    ty_args,
                                                                } if parent_ty_args.is_empty()
                                                                    && ty_args.is_empty()
                                                                    && segs.last().map(String::as_str)
                                                                        == Some("None") =>
                                                                {
                                                                    true
                                                                }
                                                                ExprKind::Call { callee, args }
                                                                    if args.len() == 1
                                                                        && matches!(
                                                                            &callee.kind,
                                                                            ExprKind::Path {
                                                                                segs,
                                                                                parent_ty_args,
                                                                                ty_args,
                                                                            } if parent_ty_args
                                                                                .is_empty()
                                                                                && ty_args
                                                                                    .is_empty()
                                                                                && segs
                                                                                    .last()
                                                                                    .map(
                                                                                        String::as_str
                                                                                    )
                                                                                    == Some("Some")
                                                                        ) =>
                                                                {
                                                                    true
                                                                }
                                                                ExprKind::Block { block, .. } => {
                                                                    block
                                                                        .tail
                                                                        .as_deref()
                                                                        .is_some_and(is_option_init)
                                                                }
                                                                ExprKind::If {
                                                                    then_blk,
                                                                    else_expr,
                                                                    ..
                                                                }
                                                                | ExprKind::IfLet {
                                                                    then_blk,
                                                                    else_expr,
                                                                    ..
                                                                } => {
                                                                    then_blk
                                                                        .tail
                                                                        .as_deref()
                                                                        .is_some_and(is_option_init)
                                                                        || else_expr
                                                                            .as_deref()
                                                                            .is_some_and(
                                                                                is_option_init,
                                                                            )
                                                                }
                                                                ExprKind::Match { arms, .. } => {
                                                                    arms.iter().any(|a| {
                                                                        is_option_init(&a.body)
                                                                    })
                                                                }
                                                                _ => false,
                                                            }
                                                        }
                                                        is_option_init(inner_ie)
                                                            .then(|| self.sema.core_option_gid())
                                                            .flatten()
                                                    })
                                                    .or_else(|| {
                                                        if let ExprKind::Block { block, .. } =
                                                            &inner_ie.kind
                                                            && block.tail.as_deref().is_some_and(
                                                                |t| {
                                                                    is_var_path(t, "__vec_lit")
                                                                        || is_var_path(
                                                                            t,
                                                                            "__vec_buf",
                                                                        )
                                                                        || is_var_path(t, "__v")
                                                                },
                                                            )
                                                        {
                                                            self.sema.core_vec_gid()
                                                        } else {
                                                            None
                                                        }
                                                    })
                                        });
                                        let prev_pref_slice = self.hint_prefer_slice;
                                        let prev_pref_int = self.hint_prefer_int;
                                        if matches!(
                                            ie.kind,
                                            ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                                        ) {
                                            self.hint_prefer_slice = true;
                                        }
                                        fn expr_has_untyped_int_branch(e: &Expr) -> bool {
                                            match &e.kind {
                                                ExprKind::Block { block, .. } => block
                                                    .tail
                                                    .as_deref()
                                                    .is_some_and(expr_has_untyped_int_branch),
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                }
                                                | ExprKind::IfLet {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => {
                                                    then_blk
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(expr_has_untyped_int_branch)
                                                        || else_expr.as_deref().is_some_and(
                                                            expr_has_untyped_int_branch,
                                                        )
                                                }
                                                ExprKind::Match { arms, .. } => arms
                                                    .iter()
                                                    .any(|a| expr_has_untyped_int_branch(&a.body)),
                                                _ => is_untyped_int_expr(e),
                                            }
                                        }
                                        let has_untyped_int_br = expr_has_untyped_int_branch(ie);
                                        if has_untyped_int_br {
                                            self.hint_prefer_int = true;
                                        }
                                        let prev_try_err_hint = self.try_err_hint;
                                        if self.try_err_hint.is_none()
                                            && self.hint_target_gid.is_some()
                                            && self.hint_target_gid == self.sema.core_result_gid()
                                            && let ExprKind::Call { callee, .. } = &ie.kind
                                            && let ExprKind::Path { parent_ty_args, .. } =
                                                &callee.kind
                                            && parent_ty_args.len() == 2
                                            && let (GenericArg::Type(t0), GenericArg::Type(t1)) =
                                                (&parent_ty_args[0], &parent_ty_args[1])
                                            && type_expr_has_infer(t0)
                                            && !type_expr_has_infer(t1)
                                            && let Ok(err_ty) = self.sema.resolve_type(
                                                t1,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            self.try_err_hint = Some(err_ty);
                                        }
                                        if self.try_err_hint.is_none() {
                                            fn extract_branch_err_arg(e: &Expr) -> Option<&Expr> {
                                                let mut cur = e;
                                                while let ExprKind::Block { block: b, .. } =
                                                    &cur.kind
                                                {
                                                    cur = b.tail.as_deref()?;
                                                }
                                                match &cur.kind {
                                                    ExprKind::Call { callee, args }
                                                        if args.len() == 1
                                                            && matches!(
                                                                &callee.kind,
                                                                ExprKind::Path {
                                                                    segs,
                                                                    parent_ty_args,
                                                                    ty_args,
                                                                } if parent_ty_args.is_empty()
                                                                    && ty_args.is_empty()
                                                                    && segs
                                                                        .last()
                                                                        .map(String::as_str)
                                                                        == Some("Some")
                                                            ) =>
                                                    {
                                                        extract_branch_err_arg(&args[0])
                                                    }
                                                    ExprKind::Call { callee, args }
                                                        if args.len() == 1
                                                            && matches!(
                                                                &callee.kind,
                                                                ExprKind::Path {
                                                                    segs,
                                                                    parent_ty_args,
                                                                    ty_args,
                                                                } if parent_ty_args.is_empty()
                                                                    && ty_args.is_empty()
                                                                    && segs
                                                                        .last()
                                                                        .map(String::as_str)
                                                                        == Some("Err")
                                                            ) =>
                                                    {
                                                        Some(&args[0])
                                                    }
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    }
                                                    | ExprKind::IfLet {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(extract_branch_err_arg)
                                                        .or_else(|| {
                                                            else_expr
                                                                .as_deref()
                                                                .and_then(extract_branch_err_arg)
                                                        }),
                                                    ExprKind::Match { arms, .. } => arms
                                                        .iter()
                                                        .find_map(|a| {
                                                            extract_branch_err_arg(&a.body)
                                                        }),
                                                    _ => None,
                                                }
                                            }
                                            if let Some(err_arg) = extract_branch_err_arg(ie)
                                                && let Some(et) = self.quick_infer_expr_ty(err_arg)
                                                && !self.sema.types.is_unsized(et)
                                            {
                                                self.try_err_hint = Some(et);
                                            }
                                        }
                                        let prev_tuple_slots = core::mem::take(&mut self.hint_partial_tuple_slots);
                                        if let ExprKind::MethodCall {
                                            receiver: col_recv,
                                            method: col_m,
                                            args: col_args,
                                            ..
                                        } = &ie.kind
                                            && col_m == "collect"
                                            && col_args.is_empty()
                                            && let ExprKind::MethodCall {
                                                receiver: map_recv,
                                                method: map_m,
                                                args: map_args,
                                                ..
                                            } = &col_recv.kind
                                            && map_m == "map"
                                            && map_args.len() == 1
                                            && let ExprKind::Closure {
                                                params: cparams,
                                                body: cbody,
                                                ..
                                            } = &map_args[0].kind
                                            && cparams.len() == 1
                                            && let Some(in_elem) =
                                                self.infer_for_iter_elem_ty(map_recv, false)
                                        {
                                            let mut ctail = cbody.as_ref();
                                            while let ExprKind::Block { block: cb, .. } = &ctail.kind {
                                                if let Some(t) = cb.tail.as_deref() {
                                                    ctail = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            if let ExprKind::Tuple(tes) = &ctail.kind
                                                && tes.len() >= 2
                                            {
                                                let cmark = self.hint_env.len();
                                                self.push_pat_hint_bindings(&cparams[0].pat, in_elem, "");
                                                let slots: Vec<Option<TypeId>> = tes
                                                    .iter()
                                                    .map(|e| self.quick_infer_expr_ty_ex(e, false))
                                                    .collect();
                                                self.hint_env.truncate(cmark);
                                                if slots.iter().any(Option::is_some) {
                                                    self.hint_partial_tuple_slots = slots;
                                                }
                                            }
                                        }
                                        let h = self
                                            .infer_local_hint(
                                                name,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                            )
                                            .filter(|&t| {
                                                !has_untyped_int_br || self.sema.types.is_int(t)
                                            })
                                            .or_else(|| {
                                                if !has_untyped_int_br {
                                                    return None;
                                                }
                                                fn find_closure_call_arg_idx(
                                                    cname: &str,
                                                    vname: &str,
                                                    e: &Expr,
                                                ) -> Option<usize> {
                                                    match &e.kind {
                                                        ExprKind::Call { callee, args } => {
                                                            if is_var_path(callee, cname)
                                                                && let Some(idx) = args
                                                                    .iter()
                                                                    .position(|a| is_var_path(a, vname))
                                                            {
                                                                return Some(idx);
                                                            }
                                                            find_closure_call_arg_idx(cname, vname, callee)
                                                                .or_else(|| {
                                                                    args.iter().find_map(|a| {
                                                                        find_closure_call_arg_idx(
                                                                            cname, vname, a,
                                                                        )
                                                                    })
                                                                })
                                                        }
                                                        ExprKind::Assign { lhs, rhs }
                                                        | ExprKind::CompoundAssign { lhs, rhs, .. }
                                                        | ExprKind::Binary { lhs, rhs, .. } => {
                                                            find_closure_call_arg_idx(cname, vname, rhs)
                                                                .or_else(|| {
                                                                    find_closure_call_arg_idx(
                                                                        cname, vname, lhs,
                                                                    )
                                                                })
                                                        }
                                                        ExprKind::FormatWrite {
                                                            target, args, ..
                                                        } => find_closure_call_arg_idx(
                                                            cname, vname, target,
                                                        )
                                                        .or_else(|| {
                                                            args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            })
                                                        }),
                                                        ExprKind::FormatPrint { args, .. }
                                                        | ExprKind::Panic { args, .. }
                                                        | ExprKind::Tuple(args)
                                                        | ExprKind::Array(args) => {
                                                            args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            })
                                                        }
                                                        ExprKind::MethodCall {
                                                            receiver, args, ..
                                                        } => find_closure_call_arg_idx(
                                                            cname, vname, receiver,
                                                        )
                                                        .or_else(|| {
                                                            args.iter().find_map(|a| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, a,
                                                                )
                                                            })
                                                        }),
                                                        ExprKind::Block { block, .. }
                                                        | ExprKind::Loop { body: block, .. } => {
                                                            find_in_stmts(
                                                                cname,
                                                                vname,
                                                                &block.stmts,
                                                                block.tail.as_deref(),
                                                            )
                                                        }
                                                        ExprKind::For { iter, body, .. } => {
                                                            find_closure_call_arg_idx(cname, vname, iter)
                                                                .or_else(|| {
                                                                    find_in_stmts(
                                                                        cname,
                                                                        vname,
                                                                        &body.stmts,
                                                                        body.tail.as_deref(),
                                                                    )
                                                                })
                                                        }
                                                        ExprKind::If {
                                                            cond,
                                                            then_blk,
                                                            else_expr,
                                                        } => find_closure_call_arg_idx(
                                                            cname, vname, cond,
                                                        )
                                                        .or_else(|| {
                                                            find_in_stmts(
                                                                cname,
                                                                vname,
                                                                &then_blk.stmts,
                                                                then_blk.tail.as_deref(),
                                                            )
                                                        })
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|ee| {
                                                                find_closure_call_arg_idx(
                                                                    cname, vname, ee,
                                                                )
                                                            })
                                                        }),
                                                        ExprKind::Unary { expr, .. }
                                                        | ExprKind::Cast { expr, .. }
                                                        | ExprKind::Try(expr) => {
                                                            find_closure_call_arg_idx(
                                                                cname, vname, expr,
                                                            )
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                fn find_in_stmts(
                                                    cname: &str,
                                                    vname: &str,
                                                    stmts: &[Stmt],
                                                    tail: Option<&Expr>,
                                                ) -> Option<usize> {
                                                    for st in stmts {
                                                        match &st.kind {
                                                            StmtKind::Let {
                                                                init: Some(e), ..
                                                            }
                                                            | StmtKind::Expr { expr: e, .. } => {
                                                                if let Some(i) =
                                                                    find_closure_call_arg_idx(
                                                                        cname, vname, e,
                                                                    )
                                                                {
                                                                    return Some(i);
                                                                }
                                                            }
                                                            _ => {}
                                                        }
                                                    }
                                                    tail.and_then(|t| {
                                                        find_closure_call_arg_idx(cname, vname, t)
                                                    })
                                                }
                                                for (ci, st) in rem.iter().enumerate() {
                                                    if let StmtKind::Let {
                                                        pat:
                                                            Pat {
                                                                kind:
                                                                    PatKind::Ident {
                                                                        name: cname,
                                                                        subpat: None,
                                                                        ..
                                                                    },
                                                                ..
                                                            },
                                                        init: Some(Expr {
                                                            kind: ExprKind::Closure { .. },
                                                            ..
                                                        }),
                                                        ..
                                                    } = &st.kind
                                                        && cname != name
                                                        && let Some(aidx) = find_in_stmts(
                                                            cname,
                                                            name,
                                                            &rem[ci + 1..],
                                                            block.tail.as_deref(),
                                                        )
                                                        && let Some((ps, _)) =
                                                            self.infer_closure_sig_hint(
                                                                cname,
                                                                &rem[ci + 1..],
                                                                block.tail.as_deref(),
                                                                expected,
                                                            )
                                                        && let Some(&pt) = ps.get(aidx)
                                                        && self.sema.types.is_int(pt)
                                                    {
                                                        return Some(pt);
                                                    }
                                                }
                                                None
                                            })
                                            .or_else(|| {
                                                if matches!(ie.kind, ExprKind::Call { .. })
                                                    && self.expr_has_unbound_generic_ret(ie)
                                                    && let Some(item_ty) = self
                                                        .infer_iter_item_hint_from_uses(
                                                            name,
                                                            rem,
                                                            block.tail.as_deref(),
                                                            expected,
                                                        )
                                                {
                                                    self.infer_iter_expr_hint(ie, item_ty)
                                                } else if ast_util::is_bare_none_path(ie)
                                                    && let Some(item_ty) = self
                                                        .infer_iter_item_hint_from_uses(
                                                            name,
                                                            rem,
                                                            block.tail.as_deref(),
                                                            expected,
                                                        )
                                                    && !self.sema.types.is_unsized(item_ty)
                                                    && let Some(ogid) = self.sema.core_option_gid()
                                                {
                                                    self.sema
                                                        .instantiate_generic_type_mono(
                                                            ogid,
                                                            vec![MonoArg::Type(item_ty)],
                                                            ie.span,
                                                        )
                                                        .ok()
                                                } else {
                                                    None
                                                }
                                            });
                                        self.hint_partial_tuple_slots = prev_tuple_slots;
                                        self.try_err_hint = prev_try_err_hint;
                                        let mut h = h.map(|t| {
                                                let mut cur = ie;
                                                while let ExprKind::Block { block: b, .. } =
                                                    &cur.kind
                                                {
                                                    if b.stmts.is_empty()
                                                        && let Some(bt) = b.tail.as_deref()
                                                    {
                                                        cur = bt;
                                                    } else {
                                                        break;
                                                    }
                                                }
                                                if !matches!(
                                                    self.sema.types.get(t),
                                                    TypeKind::Ref { .. }
                                                ) {
                                                    match &cur.kind {
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOfMut,
                                                            ..
                                                        } => self.sema.types.intern_ref(true, t),
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOf,
                                                            ..
                                                        } => self.sema.types.intern_ref(false, t),
                                                        _ => t,
                                                    }
                                                } else {
                                                    t
                                                }
                                            });
                                        self.hint_prefer_slice = prev_pref_slice;
                                        self.hint_prefer_int = prev_pref_int;
                                        self.hint_target_gid = prev_tgid;
                                        if let Some(ht) = h
                                            && let ExprKind::Call { callee, .. } = &ie.kind
                                            && let ExprKind::Path {
                                                segs,
                                                parent_ty_args,
                                                ..
                                            } = &callee.kind
                                            && segs.len() >= 2
                                            && !parent_ty_args.is_empty()
                                            && parent_ty_args.iter().any(|ga| {
                                                matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                            })
                                            && let Some(raw_g) = self.sema.resolve_generic_type_path(
                                                &segs[..segs.len() - 1],
                                                self.mod_id,
                                            )
                                            && let Some((og, mut margs)) =
                                                self.sema.mono_type_origin.get(&ht).cloned()
                                            && self.unwrap_generic_type_alias(og)
                                                == self.unwrap_generic_type_alias(raw_g)
                                        {
                                            let mut patched = false;
                                            for (idx, ga) in parent_ty_args.iter().enumerate() {
                                                if let GenericArg::Type(te) = ga
                                                    && !type_expr_has_infer(te)
                                                    && idx < margs.len()
                                                    && let Ok(explicit_t) = self.sema.resolve_type(
                                                        te,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    && margs[idx] != MonoArg::Type(explicit_t)
                                                {
                                                    margs[idx] = MonoArg::Type(explicit_t);
                                                    patched = true;
                                                }
                                            }
                                            if patched
                                                && let Ok(patched_ty) = self
                                                    .sema
                                                    .instantiate_generic_type_mono(
                                                        og, margs, ie.span,
                                                    )
                                            {
                                                h = Some(patched_ty);
                                            }
                                        }
                                        h
                                    })
                                    .or_else(|| {
                                        self.infer_unwrap_ret_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        )
                                    })
                                    .or_else(|| {
                                        self.infer_iter_next_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                        )
                                    })
                                    .or_else(|| {
                                        if let ExprKind::Array(arr_es) = &ie.kind
                                            && let Some(Expr {
                                                kind: ExprKind::Tuple(tup_es),
                                                ..
                                            }) = arr_es.first()
                                            && !tup_es.is_empty()
                                        {
                                            for st in rem {
                                                if let StmtKind::Expr {
                                                    expr:
                                                        Expr {
                                                            kind:
                                                                ExprKind::For {
                                                                    pat: for_pat,
                                                                    iter: for_iter,
                                                                    body: for_body,
                                                                    ..
                                                                },
                                                            ..
                                                        },
                                                    ..
                                                } = &st.kind
                                                    && (is_var_path(for_iter, name)
                                                        || matches!(
                                                            &for_iter.kind,
                                                            ExprKind::MethodCall {
                                                                receiver,
                                                                method,
                                                                args,
                                                                ..
                                                            } if args.is_empty()
                                                                && matches!(
                                                                    method.as_str(),
                                                                    "iter"
                                                                        | "iter_mut"
                                                                        | "into_iter"
                                                                )
                                                                && is_var_path(receiver, name)
                                                        ))
                                                    && let PatKind::Tuple {
                                                        elems: pat_elems,
                                                        ..
                                                    } = &for_pat.kind
                                                    && pat_elems.len() == tup_es.len()
                                                {
                                                    let mut slot_tys =
                                                        Vec::with_capacity(tup_es.len());
                                                    let mut any_scanned = false;
                                                    let mut ok = true;
                                                    for (ej, pj) in
                                                        tup_es.iter().zip(pat_elems.iter())
                                                    {
                                                        let scanned = if let PatKind::Ident {
                                                            name: bname,
                                                            subpat: None,
                                                            ..
                                                        } = &pj.kind
                                                            && bname != name
                                                        {
                                                            self.scan_stmts_for_var_hint(
                                                                bname,
                                                                &for_body.stmts,
                                                                for_body.tail.as_deref(),
                                                                None,
                                                            )
                                                        } else {
                                                            None
                                                        };
                                                        if let Some(st_ty) = scanned
                                                            && !self.sema.types.is_unsized(st_ty)
                                                        {
                                                            any_scanned = true;
                                                            slot_tys.push(st_ty);
                                                        } else if let Some(qt) =
                                                            self.quick_infer_expr_ty(ej)
                                                            && !self.sema.types.is_unsized(qt)
                                                        {
                                                            slot_tys.push(qt);
                                                        } else {
                                                            ok = false;
                                                            break;
                                                        }
                                                    }
                                                    if ok && any_scanned {
                                                        let tup_ty =
                                                            self.sema.types.intern_tuple(slot_tys);
                                                        return Some(self.sema.types.intern_array(
                                                            tup_ty,
                                                            arr_es.len() as u64,
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                        None
                                    })
                                    .or_else(|| {
                                        if hint_ty.is_some() || skip_local_hint {
                                            None
                                        } else {
                                            self.infer_collection_ctor_hint(
                                                name,
                                                ie,
                                                rem,
                                                block.tail.as_deref(),
                                                expected,
                                                true,
                                            )
                                        }
                                    });
                                    let hint = if let Some(ht) = hint
                                        && let Some(pt) = partial_ann
                                        && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                                        && !pa.is_empty()
                                        && pa.iter().any(|ga| {
                                            matches!(ga, GenericArg::Type(t) if !type_expr_has_infer(t))
                                        })
                                        && let Some(raw_g) =
                                            self.sema.resolve_generic_type_path(segs, self.mod_id)
                                        && let Some((og, mut margs)) =
                                            self.sema.mono_type_origin.get(&ht).cloned()
                                        && self.unwrap_generic_type_alias(og)
                                            == self.unwrap_generic_type_alias(raw_g)
                                    {
                                        let mut patched = false;
                                        let alias_param_map: Option<Vec<Option<usize>>> =
                                            if raw_g != og {
                                                let rgt = &self.sema.generic_types[raw_g.0 as usize];
                                                if let crate::rust::sema::generics::GenericTypeKind::Alias(
                                                    TypeExpr {
                                                        kind: TypeExprKind::Path { args: aargs, .. },
                                                        ..
                                                    },
                                                ) = &rgt.kind
                                                {
                                                    Some(
                                                        rgt.generics
                                                            .iter()
                                                            .map(|gp| {
                                                                let gp_name = match gp {
                                                                    GenericParam::Type {
                                                                        name, ..
                                                                    }
                                                                    | GenericParam::Const {
                                                                        name,
                                                                        ..
                                                                    } => name.as_str(),
                                                                };
                                                                aargs.iter().position(|aa| {
                                                                    matches!(
                                                                        aa,
                                                                        GenericArg::Type(TypeExpr {
                                                                            kind: TypeExprKind::Path {
                                                                                segs: s,
                                                                                args: a,
                                                                            },
                                                                            ..
                                                                        }) if s.len() == 1
                                                                            && a.is_empty()
                                                                            && s[0] == gp_name
                                                                    )
                                                                })
                                                            })
                                                            .collect(),
                                                    )
                                                } else {
                                                    None
                                                }
                                            } else {
                                                None
                                            };
                                        for (idx, ga) in pa.iter().enumerate() {
                                            let dst_idx = match &alias_param_map {
                                                Some(m) => match m.get(idx).copied().flatten() {
                                                    Some(di) => di,
                                                    None => continue,
                                                },
                                                None => idx,
                                            };
                                            if let GenericArg::Type(te) = ga
                                                && !type_expr_has_infer(te)
                                                && dst_idx < margs.len()
                                                && let Ok(explicit_t) = self.sema.resolve_type(
                                                    te,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                && margs[dst_idx] != MonoArg::Type(explicit_t)
                                            {
                                                margs[dst_idx] = MonoArg::Type(explicit_t);
                                                patched = true;
                                            }
                                        }
                                        if patched
                                            && let Ok(patched_ty) = self
                                                .sema
                                                .instantiate_generic_type_mono(og, margs, ie.span)
                                        {
                                            Some(patched_ty)
                                        } else {
                                            hint
                                        }
                                    } else {
                                        hint
                                    };
                                    let hint = if hint_ty.is_none()
                                        && !skip_local_hint
                                        && let ExprKind::Tuple(es) = &ie.kind
                                        && es.len() >= 2
                                        && hint.is_none_or(|ht| {
                                            !matches!(
                                                self.sema.types.get(ht),
                                                TypeKind::Tuple(tt) if tt.elems.len() == es.len()
                                            )
                                        }) {
                                        // Infer `let mut pairs = (ArrayVec::<_, 14>::new(), ...);`
                                        // from downstream `pairs.0.push(val)` calls even if `pairs.extend(...)`
                                        // earlier produced a non-tuple `Vec<...>` hint.
                                        (|| -> Option<TypeId> {
                                                let any_partial_ctor = es.iter().any(|e| {
                                                    matches!(
                                                        &e.kind,
                                                        ExprKind::Call { callee, args }
                                                            if args.is_empty()
                                                                && matches!(
                                                                    &callee.kind,
                                                                    ExprKind::Path { parent_ty_args, .. }
                                                                        if parent_ty_args.iter().any(|ga| {
                                                                            matches!(
                                                                                ga,
                                                                                GenericArg::Type(t) if type_expr_has_infer(t)
                                                                            )
                                                                        })
                                                                )
                                                    )
                                                });
                                                if !any_partial_ctor {
                                                    return None;
                                                }
                                                fn find_tuple_field_push_arg<'b>(
                                                    e: &'b Expr,
                                                    var: &str,
                                                    idx: usize,
                                                ) -> Option<&'b Expr> {
                                                    match &e.kind {
                                                        ExprKind::MethodCall {
                                                            receiver,
                                                            method,
                                                            args,
                                                            ..
                                                        } => {
                                                            if method == "push"
                                                                && args.len() == 1
                                                                && let ExprKind::Field {
                                                                    base,
                                                                    field: FieldName::Index(fi),
                                                                } = &receiver.kind
                                                                && *fi as usize == idx
                                                                && is_var_path(base, var)
                                                            {
                                                                return Some(&args[0]);
                                                            }
                                                            find_tuple_field_push_arg(
                                                                receiver, var, idx,
                                                            )
                                                            .or_else(|| {
                                                                args.iter().find_map(|a| {
                                                                    find_tuple_field_push_arg(
                                                                        a, var, idx,
                                                                    )
                                                                })
                                                            })
                                                        }
                                                        ExprKind::Block { block, .. }
                                                        | ExprKind::Loop { body: block, .. }
                                                        | ExprKind::While { body: block, .. }
                                                        | ExprKind::WhileLet {
                                                            body: block, ..
                                                        }
                                                        | ExprKind::For { body: block, .. } => {
                                                            find_tuple_field_push_in_stmts(
                                                                &block.stmts,
                                                                block.tail.as_deref(),
                                                                var,
                                                                idx,
                                                            )
                                                        }
                                                        ExprKind::If {
                                                            cond,
                                                            then_blk,
                                                            else_expr,
                                                        } => find_tuple_field_push_arg(
                                                            cond, var, idx,
                                                        )
                                                        .or_else(|| {
                                                            find_tuple_field_push_in_stmts(
                                                                &then_blk.stmts,
                                                                then_blk.tail.as_deref(),
                                                                var,
                                                                idx,
                                                            )
                                                        })
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|ee| {
                                                                find_tuple_field_push_arg(
                                                                    ee, var, idx,
                                                                )
                                                            })
                                                        }),
                                                        ExprKind::IfLet {
                                                            scrutinee,
                                                            then_blk,
                                                            else_expr,
                                                            ..
                                                        } => find_tuple_field_push_arg(
                                                            scrutinee, var, idx,
                                                        )
                                                        .or_else(|| {
                                                            find_tuple_field_push_in_stmts(
                                                                &then_blk.stmts,
                                                                then_blk.tail.as_deref(),
                                                                var,
                                                                idx,
                                                            )
                                                        })
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|ee| {
                                                                find_tuple_field_push_arg(
                                                                    ee, var, idx,
                                                                )
                                                            })
                                                        }),
                                                        ExprKind::Match { scrutinee, arms } => {
                                                            find_tuple_field_push_arg(
                                                                scrutinee, var, idx,
                                                            )
                                                            .or_else(|| {
                                                                arms.iter().find_map(|a| {
                                                                    find_tuple_field_push_arg(
                                                                        &a.body, var, idx,
                                                                    )
                                                                })
                                                            })
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                fn find_tuple_field_push_in_stmts<'b>(
                                                    stmts: &'b [Stmt],
                                                    tail: Option<&'b Expr>,
                                                    var: &str,
                                                    idx: usize,
                                                ) -> Option<&'b Expr> {
                                                    stmts
                                                        .iter()
                                                        .find_map(|s| match &s.kind {
                                                            StmtKind::Expr { expr, .. } => {
                                                                find_tuple_field_push_arg(
                                                                    expr, var, idx,
                                                                )
                                                            }
                                                            StmtKind::Let {
                                                                init: Some(i), ..
                                                            } => find_tuple_field_push_arg(
                                                                i, var, idx,
                                                            ),
                                                            _ => None,
                                                        })
                                                        .or_else(|| {
                                                            tail.and_then(|t| {
                                                                find_tuple_field_push_arg(
                                                                    t, var, idx,
                                                                )
                                                            })
                                                        })
                                                }
                                                let mut slot_tys = Vec::with_capacity(es.len());
                                                for (j, ej) in es.iter().enumerate() {
                                                    if let ExprKind::Call { callee, args } =
                                                        &ej.kind
                                                        && args.is_empty()
                                                        && let ExprKind::Path {
                                                            segs,
                                                            parent_ty_args,
                                                            ..
                                                        } = &callee.kind
                                                        && segs.len() >= 2
                                                        && !parent_ty_args.is_empty()
                                                        && let Some(gid) = self
                                                            .sema
                                                            .resolve_generic_type_path(
                                                                &segs[..segs.len() - 1],
                                                                self.mod_id,
                                                            )
                                                    {
                                                        let has_infer = parent_ty_args.iter().any(|ga| {
                                                            matches!(
                                                                ga,
                                                                GenericArg::Type(t) if type_expr_has_infer(t)
                                                            )
                                                        });
                                                        let push_ty = if has_infer {
                                                            let arg_e =
                                                                find_tuple_field_push_in_stmts(
                                                                    rem,
                                                                    block.tail.as_deref(),
                                                                    name,
                                                                    j,
                                                                )?;
                                                            self.quick_infer_expr_ty(arg_e)
                                                        } else {
                                                            None
                                                        };
                                                        let mut margs = Vec::with_capacity(
                                                            parent_ty_args.len(),
                                                        );
                                                        let mut ok = true;
                                                        for ga in parent_ty_args {
                                                            match ga {
                                                                GenericArg::Type(t)
                                                                    if matches!(
                                                                        t.kind,
                                                                        TypeExprKind::Infer
                                                                    ) =>
                                                                {
                                                                    if let Some(pt) = push_ty {
                                                                        margs.push(MonoArg::Type(
                                                                            pt,
                                                                        ));
                                                                    } else {
                                                                        ok = false;
                                                                        break;
                                                                    }
                                                                }
                                                                GenericArg::Type(t) => {
                                                                    if let Ok(rt) =
                                                                        self.sema.resolve_type(
                                                                            t,
                                                                            self.mod_id,
                                                                            self.self_ty,
                                                                        )
                                                                    {
                                                                        margs.push(MonoArg::Type(
                                                                            rt,
                                                                        ));
                                                                    } else if let TypeExprKind::Path {
                                                                        segs: csegs,
                                                                        args: cargs,
                                                                    } = &t.kind
                                                                        && cargs.is_empty()
                                                                        && let Some((cv, _)) = self
                                                                            .sema
                                                                            .resolve_const_path(
                                                                                csegs,
                                                                                self.mod_id,
                                                                                self.self_ty,
                                                                            )
                                                                        && let Some(v) =
                                                                            cv.as_i128()
                                                                    {
                                                                        margs.push(MonoArg::Const(
                                                                            v,
                                                                        ));
                                                                    } else {
                                                                        ok = false;
                                                                        break;
                                                                    }
                                                                }
                                                                GenericArg::Const(ce) => {
                                                                    if let Ok((cv, _)) =
                                                                        self.sema.eval_const_expr(
                                                                            ce,
                                                                            Some(TY_USIZE),
                                                                            self.mod_id,
                                                                            self.self_ty,
                                                                        )
                                                                        && let Some(v) =
                                                                            cv.as_i128()
                                                                    {
                                                                        margs.push(MonoArg::Const(
                                                                            v,
                                                                        ));
                                                                    } else {
                                                                        ok = false;
                                                                        break;
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        if ok
                                                            && let Ok(cty) = self
                                                                .sema
                                                                .instantiate_generic_type_mono(
                                                                    gid, margs, ej.span,
                                                                )
                                                        {
                                                            slot_tys.push(cty);
                                                            continue;
                                                        }
                                                        return None;
                                                    }
                                                    let qt = self.quick_infer_expr_ty(ej)?;
                                                    slot_tys.push(qt);
                                                }
                                                Some(self.sema.types.intern_tuple(slot_tys))
                                        })()
                                        .or(hint)
                                    } else {
                                        hint
                                    };
                                    if is_untyped_int_expr(ie) {
                                        hint_ty = hint.filter(|&t| self.sema.types.is_int(t));
                                    } else if is_untyped_float_expr(ie) {
                                        hint_ty = hint.filter(|&t| self.sema.types.is_float(t));
                                    } else if matches!(&ie.kind, ExprKind::Range { .. })
                                        || matches!(
                                            &ie.kind,
                                            ExprKind::MethodCall { method, args, .. }
                                                if matches!(method.as_str(), "map_or" | "unwrap_or")
                                                    && args.first().is_some_and(|a| matches!(a.kind, ExprKind::Range { .. }))
                                        )
                                    {
                                        hint_ty = hint.filter(|&t| !self.sema.types.is_int(t));
                                    } else if let Some(ht) = hint
                                        && let sl_ty = self.sema.types.deref_inner(ht).unwrap_or(ht)
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(sl_ty).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && {
                                            fn is_vec_init_expr(e: &Expr) -> bool {
                                                match &e.kind {
                                                    ExprKind::Block { block: vb, .. } => {
                                                        vb.tail.as_deref().is_some_and(|t| {
                                                            is_var_path(t, "__v")
                                                                || is_var_path(t, "__vec_lit")
                                                                || is_var_path(t, "__vec_buf")
                                                                || is_vec_init_expr(t)
                                                        })
                                                    }
                                                    ExprKind::Call { callee, .. } => matches!(
                                                        &callee.kind,
                                                        ExprKind::Path {
                                                            segs,
                                                            parent_ty_args,
                                                            ty_args,
                                                        } if parent_ty_args.is_empty()
                                                            && ty_args.is_empty()
                                                            && segs.len() >= 2
                                                            && segs[segs.len() - 2] == "Vec"
                                                            && matches!(
                                                                segs.last().map(String::as_str),
                                                                Some("new" | "with_capacity")
                                                            )
                                                    ),
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => {
                                                        then_blk
                                                            .tail
                                                            .as_deref()
                                                            .is_some_and(is_vec_init_expr)
                                                            || else_expr
                                                                .as_deref()
                                                                .is_some_and(is_vec_init_expr)
                                                    }
                                                    _ => false,
                                                }
                                            }
                                            is_vec_init_expr(ie)
                                        }
                                        && let Some(vgid) = self.sema.core_vec_gid()
                                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(elem)],
                                            ie.span,
                                        )
                                    {
                                        hint_ty = Some(vty);
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let Some(pt) = partial_ann
                                        && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                                        && pa.len() == 2
                                        && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
                                        && let Some(pa_gid) = self
                                            .sema
                                            .resolve_generic_type_path(segs, self.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && {
                                            let gs = &self.sema.generic_types[pa_gid.0 as usize]
                                                .generics;
                                            gs.len() == 2
                                                && matches!(gs[0], GenericParam::Type { .. })
                                                && matches!(gs[1], GenericParam::Const { .. })
                                        }
                                        && let Some(cap_val) = match &pa[1] {
                                            GenericArg::Const(ce) => self
                                                .sema
                                                .eval_const_expr(
                                                    ce,
                                                    Some(TY_USIZE),
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .ok()
                                                .and_then(|(cv, _)| cv.as_i128()),
                                            GenericArg::Type(TypeExpr {
                                                kind:
                                                    TypeExprKind::Path {
                                                        segs: csegs,
                                                        args: cargs,
                                                    },
                                                ..
                                            }) if cargs.is_empty() => self
                                                .sema
                                                .resolve_const_path(
                                                    csegs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .and_then(|(cv, _)| cv.as_i128()),
                                            _ => None,
                                        }
                                        && let Ok(avty) = self.sema.instantiate_generic_type_mono(
                                            pa_gid,
                                            vec![MonoArg::Type(elem), MonoArg::Const(cap_val)],
                                            ie.span,
                                        )
                                    {
                                        hint_ty = Some(avty);
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let Some(arr_len) = {
                                            let mut arr_expr_len = |ae: &Expr| -> Option<u64> {
                                                match &ae.kind {
                                                    ExprKind::Array(es) => Some(es.len() as u64),
                                                    ExprKind::ArrayRepeat { count, .. } => self
                                                        .sema
                                                        .eval_const_expr(
                                                            count,
                                                            Some(TY_USIZE),
                                                            self.mod_id,
                                                            self.self_ty,
                                                        )
                                                        .ok()
                                                        .and_then(|(cv, _)| cv.as_i128())
                                                        .filter(|&n| n >= 0)
                                                        .map(|n| n as u64),
                                                    _ => None,
                                                }
                                            };
                                            match &ie.kind {
                                                ExprKind::Match { arms, .. } => {
                                                    arms.iter().find_map(|a| arr_expr_len(&a.body))
                                                }
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => then_blk
                                                    .tail
                                                    .as_deref()
                                                    .and_then(&mut arr_expr_len)
                                                    .or_else(|| {
                                                        else_expr
                                                            .as_deref()
                                                            .and_then(&mut arr_expr_len)
                                                    }),
                                                _ => arr_expr_len(ie),
                                            }
                                        }
                                    {
                                        hint_ty = Some(self.sema.types.intern_array(elem, arr_len));
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let ExprKind::MethodCall {
                                            receiver: arr_recv,
                                            method: rm,
                                            args: rargs,
                                            ..
                                        } = &ie.kind
                                        && rm == "map"
                                        && rargs.len() == 1
                                        && let Some(n) = match &arr_recv.kind {
                                            ExprKind::Array(es) => Some(es.len() as u64),
                                            ExprKind::ArrayRepeat { count, .. } => self
                                                .sema
                                                .eval_const_expr(
                                                    count,
                                                    Some(TY_USIZE),
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .ok()
                                                .and_then(|(cv, _)| cv.as_i128())
                                                .filter(|&n| n >= 0)
                                                .map(|n| n as u64),
                                            _ => None,
                                        }
                                    {
                                        hint_ty = Some(self.sema.types.intern_array(elem, n));
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let Some(pt) = partial_ann
                                        && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                                        && pa.len() == 1
                                        && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
                                        && let Some(vgid) = self.sema.core_vec_gid()
                                        && self
                                            .sema
                                            .resolve_generic_type_path(segs, self.mod_id)
                                            .is_some_and(|g| {
                                                self.unwrap_generic_type_alias(g) == vgid
                                            })
                                        && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                                            vgid,
                                            vec![MonoArg::Type(elem)],
                                            ie.span,
                                        )
                                    {
                                        hint_ty = Some(vty);
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let Some(pt) = partial_ann
                                        && let TypeExprKind::Path { segs, args: pa } = &pt.kind
                                        && pa.len() == 2
                                        && matches!(&pa[0], GenericArg::Type(te) if type_expr_has_infer(te))
                                        && let Some(pa_gid) = self
                                            .sema
                                            .resolve_generic_type_path(segs, self.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && {
                                            let gs = &self.sema.generic_types[pa_gid.0 as usize]
                                                .generics;
                                            gs.len() == 2
                                                && matches!(gs[0], GenericParam::Type { .. })
                                                && matches!(gs[1], GenericParam::Const { .. })
                                        }
                                        && let Some(cap_val) = match &pa[1] {
                                            GenericArg::Const(ce) => self
                                                .sema
                                                .eval_const_expr(
                                                    ce,
                                                    Some(TY_USIZE),
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .ok()
                                                .and_then(|(cv, _)| cv.as_i128()),
                                            GenericArg::Type(TypeExpr {
                                                kind:
                                                    TypeExprKind::Path {
                                                        segs: csegs,
                                                        args: cargs,
                                                    },
                                                ..
                                            }) if cargs.is_empty() => self
                                                .sema
                                                .resolve_const_path(
                                                    csegs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .and_then(|(cv, _)| cv.as_i128()),
                                            _ => None,
                                        }
                                        && let Ok(avty) = self.sema.instantiate_generic_type_mono(
                                            pa_gid,
                                            vec![MonoArg::Type(elem), MonoArg::Const(cap_val)],
                                            ie.span,
                                        )
                                    {
                                        hint_ty = Some(avty);
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let ExprKind::Call { callee, .. } = &ie.kind
                                        && let ExprKind::Path { segs, .. } = &callee.kind
                                        && let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                        && let Some(box_gid) = self.sema.core_box_gid()
                                        && let Some(ret_te) =
                                            self.sema.generic_fns[gfid.0 as usize].decl.ret.clone()
                                        && let tpl_mod =
                                            self.sema.generic_fns[gfid.0 as usize].mod_id
                                        && let TypeExprKind::Path {
                                            segs: rsegs,
                                            args: rargs,
                                        } = &ret_te.kind
                                        && rargs.len() == 1
                                        && matches!(
                                            &rargs[0],
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Slice(_),
                                                ..
                                            })
                                        )
                                        && self
                                            .sema
                                            .resolve_generic_type_path(rsegs, tpl_mod)
                                            .is_some_and(|g| {
                                                self.unwrap_generic_type_alias(g) == box_gid
                                            })
                                        && let Ok(bty) = self.sema.instantiate_generic_type_mono(
                                            box_gid,
                                            vec![MonoArg::Type(ht)],
                                            ie.span,
                                        )
                                    {
                                        hint_ty = Some(bty);
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let ExprKind::MethodCall {
                                            receiver, method, ..
                                        } = &ie.kind
                                        && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                                        && let rty =
                                            self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw)
                                        && let Some((_, _, fdecl, _, _, _)) =
                                            self.sema.find_generic_impl_method(rty, method)
                                        && let Some(ret_te) = &fdecl.ret
                                        && let TypeExprKind::Ref { mutable, inner } = &ret_te.kind
                                        && matches!(inner.kind, TypeExprKind::Slice(_))
                                    {
                                        hint_ty = Some(self.sema.types.intern_ref(*mutable, ht));
                                    } else if let Some(ht) = hint
                                        && let TypeKind::Slice(elem) =
                                            self.sema.types.get(ht).clone()
                                        && !self.sema.types.is_unsized(elem)
                                        && let Some(is_mut) = {
                                            let mut cur = ie;
                                            while let ExprKind::Block { block, .. } = &cur.kind {
                                                if let Some(t) = block.tail.as_deref() {
                                                    cur = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            if let ExprKind::Call { callee, .. } = &cur.kind
                                                && let ExprKind::Path { segs, .. } = &callee.kind
                                            {
                                                match segs.last().map(String::as_str) {
                                                    Some("from_raw_parts") => Some(false),
                                                    Some("from_raw_parts_mut") => Some(true),
                                                    _ => None,
                                                }
                                            } else {
                                                None
                                            }
                                        }
                                    {
                                        hint_ty = Some(self.sema.types.intern_ref(is_mut, ht));
                                    } else if let Some(ht) = hint
                                        && let TypeKind::DynTrait(dt) =
                                            self.sema.types.get(ht).clone()
                                        && dt.name == "Future"
                                        && let Some(&(_, out_ty)) =
                                            dt.assoc_bindings.iter().find(|(k, _)| k == "Output")
                                        && matches!(
                                            &ie.kind,
                                            ExprKind::MethodCall { method, args, .. }
                                                if method == "map" && args.len() == 1
                                        )
                                    {
                                        if closure_sig_hint.is_none() {
                                            closure_sig_hint = Some((Vec::new(), Some(out_ty)));
                                        }
                                    } else if hint_ty.is_none()
                                        && let ExprKind::MethodCall {
                                            receiver: inner_recv,
                                            ..
                                        } = &ie.kind
                                        && self.expr_has_unbound_generic_ret(ie)
                                        && let Some(inner_ty) = self.quick_infer_expr_ty(inner_recv)
                                        && hint.is_none_or(|ht| {
                                            self.sema.types.is_unsized(ht)
                                                || self
                                                    .sema
                                                    .mono_type_origin
                                                    .get(&ht)
                                                    .map(|(g, _)| *g)
                                                    != self
                                                        .sema
                                                        .mono_type_origin
                                                        .get(&inner_ty)
                                                        .map(|(g, _)| *g)
                                        })
                                        && let Some(ptr_hint) = {
                                            // Propagate `Invariants<Alignment = ..., Validity = ...>`
                                            // from a subsequent `ptr.as_ref()` / `ptr.as_mut()` call
                                            // back onto `let ptr = ptr.recall_validity();`.
                                            fn find_direct_method_on_var<'a>(
                                                var: &str,
                                                stmts: &'a [Stmt],
                                                tail: Option<&'a Expr>,
                                            ) -> Option<&'a str>
                                            {
                                                fn scan_e<'a>(
                                                    var: &str,
                                                    e: &'a Expr,
                                                ) -> Option<&'a str>
                                                {
                                                    match &e.kind {
                                                        ExprKind::MethodCall {
                                                            receiver,
                                                            method,
                                                            args,
                                                            ..
                                                        } => {
                                                            if is_var_path(receiver, var) {
                                                                return Some(method.as_str());
                                                            }
                                                            scan_e(var, receiver).or_else(|| {
                                                                args.iter()
                                                                    .find_map(|a| scan_e(var, a))
                                                            })
                                                        }
                                                        ExprKind::Block { block, .. } => {
                                                            find_direct_method_on_var(
                                                                var,
                                                                &block.stmts,
                                                                block.tail.as_deref(),
                                                            )
                                                        }
                                                        ExprKind::Try(inner)
                                                        | ExprKind::Unary { expr: inner, .. } => {
                                                            scan_e(var, inner)
                                                        }
                                                        ExprKind::Call { args, .. } => {
                                                            args.iter().find_map(|a| scan_e(var, a))
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                for s in stmts {
                                                    match &s.kind {
                                                        StmtKind::Expr { expr, .. } => {
                                                            if let Some(m) = scan_e(var, expr) {
                                                                return Some(m);
                                                            }
                                                        }
                                                        StmtKind::Let { pat, init, .. } => {
                                                            if let Some(ie) = init
                                                                && let Some(m) = scan_e(var, ie)
                                                            {
                                                                return Some(m);
                                                            }
                                                            if ast_util::pat_binds_name(pat, var) {
                                                                return None;
                                                            }
                                                        }
                                                        StmtKind::Item(_) => {}
                                                    }
                                                }
                                                tail.and_then(|t| scan_e(var, t))
                                            }
                                            find_direct_method_on_var(
                                                name,
                                                rem,
                                                block.tail.as_deref(),
                                            )
                                            .and_then(
                                                |m| {
                                                    self.infer_invariants_ptr_hint(
                                                        inner_ty, m, ie.span,
                                                    )
                                                },
                                            )
                                        }
                                    {
                                        hint_ty = Some(ptr_hint);
                                    } else if let Some(ht) = hint
                                        && (!self.sema.types.is_unsized(ht)
                                            || (matches!(
                                                self.sema.types.get(ht),
                                                TypeKind::Slice(_)
                                            ) && matches!(
                                                ie.kind,
                                                ExprKind::Array(_) | ExprKind::ArrayRepeat { .. }
                                            )))
                                    {
                                        let is_fn_ptr_hint = matches!(
                                        self.sema.types.get(ht),
                                        TypeKind::FnPtr(_)
                                    ) || self
                                        .sema
                                        .mono_type_origin
                                        .get(&ht)
                                        .is_some_and(|(og, ma)| {
                                            Some(*og) == self.sema.core_option_gid()
                                                && matches!(
                                                    ma.first(),
                                                    Some(MonoArg::Type(it))
                                                        if matches!(self.sema.types.get(*it), TypeKind::FnPtr(_))
                                                )
                                        });
                                        let init_has_closure = {
                                            fn has_cl(e: &Expr) -> bool {
                                                match &e.kind {
                                                    ExprKind::Closure { .. } => true,
                                                    ExprKind::Call { args, .. } => {
                                                        args.iter().any(has_cl)
                                                    }
                                                    ExprKind::Block { block, .. } => {
                                                        block.tail.as_deref().is_some_and(has_cl)
                                                    }
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    }
                                                    | ExprKind::IfLet {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => {
                                                        then_blk.tail.as_deref().is_some_and(has_cl)
                                                            || else_expr
                                                                .as_deref()
                                                                .is_some_and(has_cl)
                                                    }
                                                    ExprKind::Match { arms, .. } => {
                                                        arms.iter().any(|a| has_cl(&a.body))
                                                    }
                                                    _ => false,
                                                }
                                            }
                                            has_cl(ie)
                                        };
                                        if is_fn_ptr_hint && init_has_closure {
                                            // Do not force `fn(...)` / `Option<fn(...)>` onto a closure
                                            // initializer that may capture environment variables.
                                        } else {
                                            let mut ref_muts = Vec::new();
                                            let mut cur = ie;
                                            while let ExprKind::Unary {
                                                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                                expr,
                                            } = &cur.kind
                                            {
                                                ref_muts.push(*op == UnaryOp::AddrOfMut);
                                                cur = expr;
                                            }
                                            if ref_muts.is_empty()
                                                && !matches!(
                                                    self.sema.types.get(ht),
                                                    TypeKind::Ref { .. }
                                                )
                                            {
                                                fn arm_addr_of_mut(e: &Expr) -> Option<bool> {
                                                    match &e.kind {
                                                        ExprKind::Unary {
                                                            op:
                                                                op @ (UnaryOp::AddrOf
                                                                | UnaryOp::AddrOfMut),
                                                            ..
                                                        } => Some(*op == UnaryOp::AddrOfMut),
                                                        ExprKind::Block { block, .. } => block
                                                            .tail
                                                            .as_deref()
                                                            .and_then(arm_addr_of_mut),
                                                        _ => None,
                                                    }
                                                }
                                                let branch_ref_mut = match &ie.kind {
                                                    ExprKind::Match { arms, .. } => arms
                                                        .iter()
                                                        .find_map(|a| arm_addr_of_mut(&a.body)),
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    }
                                                    | ExprKind::IfLet {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(arm_addr_of_mut)
                                                        .or_else(|| {
                                                            else_expr
                                                                .as_deref()
                                                                .and_then(arm_addr_of_mut)
                                                        }),
                                                    _ => None,
                                                };
                                                if let Some(is_mut) = branch_ref_mut {
                                                    ref_muts.push(is_mut);
                                                }
                                            }
                                            if !ref_muts.is_empty() {
                                                let mut h_refs = 0usize;
                                                let mut h_cur = ht;
                                                while let TypeKind::Ref { inner, .. } =
                                                    self.sema.types.get(h_cur).clone()
                                                {
                                                    h_refs += 1;
                                                    h_cur = inner;
                                                }
                                                if let Some(elem) = match self.sema.types.get(h_cur)
                                                {
                                                    TypeKind::Slice(e) => Some(*e),
                                                    _ => self.sema.vec_elem_ty(h_cur),
                                                } && let ExprKind::Array(es) = &cur.kind
                                                {
                                                    let mut wrapped = self
                                                        .sema
                                                        .types
                                                        .intern_array(elem, es.len() as u64);
                                                    for &m in ref_muts.iter().rev() {
                                                        wrapped =
                                                            self.sema.types.intern_ref(m, wrapped);
                                                    }
                                                    hint_ty = Some(wrapped);
                                                } else if ref_muts.len() >= h_refs {
                                                    let mut wrapped = h_cur;
                                                    for &m in ref_muts.iter().rev() {
                                                        wrapped =
                                                            self.sema.types.intern_ref(m, wrapped);
                                                    }
                                                    hint_ty = Some(wrapped);
                                                } else {
                                                    let mut wrapped = ht;
                                                    for &m in ref_muts.iter().rev().skip(h_refs) {
                                                        wrapped =
                                                            self.sema.types.intern_ref(m, wrapped);
                                                    }
                                                    hint_ty = Some(wrapped);
                                                }
                                            } else if let ExprKind::Call { callee, args } = &ie.kind
                                                && args.is_empty()
                                                && let ExprKind::Path { segs, .. } = &callee.kind
                                                && matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("null" | "null_mut")
                                                )
                                                && let TypeKind::Ref { inner, .. } =
                                                    self.sema.types.get(ht).clone()
                                            {
                                                let is_mut = segs.last().map(String::as_str)
                                                    == Some("null_mut");
                                                hint_ty =
                                                    Some(self.sema.types.intern_ptr(is_mut, inner));
                                            } else if let ExprKind::Call { callee, args } = &ie.kind
                                                && args.len() == 1
                                                && let ExprKind::Path { segs, .. } = &callee.kind
                                                && segs.len() >= 2
                                                && segs[segs.len() - 2] == "ManuallyDrop"
                                                && segs.last().map(String::as_str) == Some("new")
                                            {
                                                if (expr_needs_inference_hint(&args[0])
                                                    || self.quick_infer_expr_ty(&args[0]).is_none())
                                                    && !self
                                                        .sema
                                                        .mono_type_origin
                                                        .get(&ht)
                                                        .is_some_and(|(gid, _)| {
                                                            self.sema.generic_types[gid.0 as usize]
                                                                .name
                                                                == "ManuallyDrop"
                                                        })
                                                    && let Some(md_gid) =
                                                        self.sema.resolve_generic_type_path(
                                                            &[
                                                                String::new(),
                                                                String::from("core"),
                                                                String::from("mem"),
                                                                String::from("ManuallyDrop"),
                                                            ],
                                                            self.mod_id,
                                                        )
                                                    && let Ok(md_ty) =
                                                        self.sema.instantiate_generic_type_mono(
                                                            md_gid,
                                                            vec![MonoArg::Type(ht)],
                                                            ie.span,
                                                        )
                                                {
                                                    hint_ty = Some(md_ty);
                                                } else if self
                                                    .sema
                                                    .mono_type_origin
                                                    .get(&ht)
                                                    .is_some_and(|(gid, _)| {
                                                        self.sema.generic_types[gid.0 as usize].name
                                                            == "ManuallyDrop"
                                                    })
                                                {
                                                    hint_ty = Some(ht);
                                                }
                                            } else if let TypeKind::Slice(_) =
                                                self.sema.types.get(ht)
                                                && matches!(
                                                    ie.kind,
                                                    ExprKind::Array(_)
                                                        | ExprKind::ArrayRepeat { .. }
                                                )
                                            {
                                                fn slice_to_nested_array(
                                                    this: &mut BodyChecker<'_>,
                                                    t: TypeId,
                                                    e: &Expr,
                                                ) -> Option<TypeId>
                                                {
                                                    let TypeKind::Slice(elem) =
                                                        this.sema.types.get(t).clone()
                                                    else {
                                                        return (!this.sema.types.is_unsized(t))
                                                            .then_some(t);
                                                    };
                                                    match &e.kind {
                                                        ExprKind::Array(es) => {
                                                            let inner = if matches!(
                                                                this.sema.types.get(elem),
                                                                TypeKind::Slice(_)
                                                            ) {
                                                                slice_to_nested_array(
                                                                    this,
                                                                    elem,
                                                                    es.first()?,
                                                                )?
                                                            } else if !this
                                                                .sema
                                                                .types
                                                                .is_unsized(elem)
                                                            {
                                                                elem
                                                            } else {
                                                                return None;
                                                            };
                                                            Some(this.sema.types.intern_array(
                                                                inner,
                                                                es.len() as u64,
                                                            ))
                                                        }
                                                        ExprKind::ArrayRepeat { value, count } => {
                                                            let (cv, _) = this
                                                                .sema
                                                                .eval_const_expr(
                                                                    count,
                                                                    Some(TY_USIZE),
                                                                    this.mod_id,
                                                                    this.self_ty,
                                                                )
                                                                .ok()?;
                                                            let n = cv.as_i128()?;
                                                            if n < 0 {
                                                                return None;
                                                            }
                                                            let inner = if matches!(
                                                                this.sema.types.get(elem),
                                                                TypeKind::Slice(_)
                                                            ) {
                                                                slice_to_nested_array(
                                                                    this, elem, value,
                                                                )?
                                                            } else if !this
                                                                .sema
                                                                .types
                                                                .is_unsized(elem)
                                                            {
                                                                elem
                                                            } else {
                                                                return None;
                                                            };
                                                            Some(
                                                                this.sema
                                                                    .types
                                                                    .intern_array(inner, n as u64),
                                                            )
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                hint_ty = slice_to_nested_array(self, ht, ie);
                                            } else {
                                                hint_ty = Some(ht);
                                            }
                                        }
                                    }
                                    if hint_ty.is_none() {
                                        // Infer tuple-typed locals with untyped int fields from
                                        // `var.idx` usages (e.g. `let mut run = (NO_BLOCK, 0); run.1 > cap`,
                                        // `let len = match ... { ... => (Len::Char, 2) }; i += len.1`).
                                        let sample_tup: Option<&[Expr]> = match &ie.kind {
                                            ExprKind::Tuple(es) if !es.is_empty() => {
                                                Some(es.as_slice())
                                            }
                                            ExprKind::Match { arms, .. } => {
                                                arms.iter().find_map(|a| match &a.body.kind {
                                                    ExprKind::Tuple(es) if !es.is_empty() => {
                                                        Some(es.as_slice())
                                                    }
                                                    _ => None,
                                                })
                                            }
                                            _ => None,
                                        };
                                        if let Some(es) = sample_tup
                                            && es.iter().any(is_untyped_int_expr)
                                        {
                                            let mut tys = Vec::with_capacity(es.len());
                                            let mut any_inferred = false;
                                            let mut all_ok = true;
                                            for (j, e) in es.iter().enumerate() {
                                                if is_untyped_int_expr(e) {
                                                    if let Some(ft) = self
                                                        .scan_stmts_for_tuple_field_hint(
                                                            name,
                                                            j as u32,
                                                            rem,
                                                            block.tail.as_deref(),
                                                        )
                                                        .filter(|&t| self.sema.types.is_int(t))
                                                    {
                                                        tys.push(ft);
                                                        any_inferred = true;
                                                    } else {
                                                        tys.push(TY_I32);
                                                    }
                                                } else if let Some(et) = self.quick_infer_expr_ty(e)
                                                {
                                                    tys.push(et);
                                                } else {
                                                    all_ok = false;
                                                    break;
                                                }
                                            }
                                            if all_ok && any_inferred {
                                                hint_ty = Some(self.sema.types.intern_tuple(tys));
                                            }
                                        }
                                    }
                                    if hint_ty.is_none()
                                        && let Some((pa_segs, pa_args)) = partial_ann
                                            .and_then(|te| match &te.kind {
                                                TypeExprKind::Path { segs, args } => {
                                                    Some((segs.as_slice(), args.as_slice()))
                                                }
                                                _ => None,
                                            })
                                            .or_else(|| match &ie.kind {
                                                ExprKind::Call { callee, args }
                                                    if args.is_empty() =>
                                                {
                                                    match &callee.kind {
                                                        ExprKind::Path {
                                                            segs,
                                                            parent_ty_args,
                                                            ..
                                                        } if segs.len() >= 2
                                                            && parent_ty_args.len() == 2 =>
                                                        {
                                                            Some((
                                                                &segs[..segs.len() - 1],
                                                                parent_ty_args.as_slice(),
                                                            ))
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                _ => None,
                                            })
                                        && pa_args.len() == 2
                                        && matches!(&pa_args[0], GenericArg::Type(t) if type_expr_has_infer(t))
                                        && let Some(pa_gid) = self
                                            .sema
                                            .resolve_generic_type_path(pa_segs, self.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && {
                                            let gs = &self.sema.generic_types[pa_gid.0 as usize]
                                                .generics;
                                            gs.len() == 2
                                                && matches!(gs[0], GenericParam::Type { .. })
                                                && matches!(gs[1], GenericParam::Const { .. })
                                        }
                                        && let Some(cap_val) = match &pa_args[1] {
                                            GenericArg::Const(ce) => self
                                                .sema
                                                .eval_const_expr(
                                                    ce,
                                                    Some(TY_USIZE),
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .ok()
                                                .and_then(|(cv, _)| cv.as_i128()),
                                            GenericArg::Type(TypeExpr {
                                                kind:
                                                    TypeExprKind::Path {
                                                        segs: csegs,
                                                        args: cargs,
                                                    },
                                                ..
                                            }) if cargs.is_empty() => self
                                                .sema
                                                .resolve_const_path(
                                                    csegs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .and_then(|(cv, _)| cv.as_i128()),
                                            _ => None,
                                        }
                                        && let Some(elem) = self
                                            .scan_stmts_for_method_args(
                                                name,
                                                &["push", "try_push"],
                                                1,
                                                rem,
                                                block.tail.as_deref(),
                                                false,
                                            )
                                            .and_then(|ts| ts.first().copied())
                                        && let Ok(ht) = self.sema.instantiate_generic_type_mono(
                                            pa_gid,
                                            vec![MonoArg::Type(elem), MonoArg::Const(cap_val)],
                                            ie.span,
                                        )
                                    {
                                        hint_ty = Some(ht);
                                    }
                                    if hint_ty.is_none()
                                        && let Some(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: pa_segs,
                                                    args: pa_args,
                                                },
                                            ..
                                        }) = partial_ann
                                        && let Some(vty) = self.infer_partial_vec_struct_hint(
                                            pa_segs,
                                            pa_args,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                        )
                                    {
                                        hint_ty = Some(vty);
                                    }
                                    let ie_core_is_zero_arg = {
                                        let mut cur = ie;
                                        for _ in 0..4 {
                                            match &cur.kind {
                                                ExprKind::Try(inner) => cur = inner.as_ref(),
                                                ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args,
                                                    ..
                                                } if args.is_empty()
                                                    && matches!(
                                                        method.as_str(),
                                                        "ok" | "unwrap" | "expect"
                                                    ) =>
                                                {
                                                    cur = receiver.as_ref();
                                                }
                                                _ => break,
                                            }
                                        }
                                        !matches!(
                                            &cur.kind,
                                            ExprKind::Call { args, .. }
                                                | ExprKind::MethodCall { args, .. }
                                                if !args.is_empty()
                                        )
                                    };
                                    if hint_ty.is_none()
                                        && ie_core_is_zero_arg
                                        && let Some(TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: pa_segs,
                                                    args: pa_args,
                                                },
                                            ..
                                        }) = partial_ann
                                        && pa_args.len() >= 2
                                        && pa_args.iter().any(|ga| {
                                            matches!(ga, GenericArg::Type(t) if !type_expr_has_infer(t))
                                        })
                                        && pa_args.iter().any(|ga| {
                                            matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t))
                                        })
                                        && let Some(pa_gid) = self
                                            .sema
                                            .resolve_generic_type_path(pa_segs, self.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                        && Some(pa_gid) != self.sema.core_result_gid()
                                        && Some(pa_gid) != self.sema.core_option_gid()
                                    {
                                        let mut filled = Vec::with_capacity(pa_args.len());
                                        let mut ok = true;
                                        for ga in pa_args {
                                            match ga {
                                                GenericArg::Type(te) if !type_expr_has_infer(te) => {
                                                    if let Ok(rt) = self.sema.resolve_type(
                                                        te,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    ) {
                                                        filled.push(MonoArg::Type(rt));
                                                    } else {
                                                        ok = false;
                                                        break;
                                                    }
                                                }
                                                GenericArg::Type(_) => {
                                                    filled.push(MonoArg::Type(TY_UNIT));
                                                }
                                                _ => {
                                                    ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                        if ok
                                            && let Ok(ht) = self.sema.instantiate_generic_type_mono(
                                                pa_gid, filled, ie.span,
                                            )
                                        {
                                            hint_ty = Some(ht);
                                        }
                                    }
                                    if hint_ty.is_none()
                                        && let ExprKind::StructLit {
                                            path: sl_path,
                                            ty_args: sl_targs,
                                            ..
                                        } = &ie.kind
                                        && sl_targs.is_empty()
                                        && let Some(sl_gid) = self
                                            .sema
                                            .resolve_generic_type_path(sl_path, self.mod_id)
                                        && let Some(ret_ok) = {
                                            let rty = expected.unwrap_or(self.ret_ty);
                                            match self.sema.types.get(rty) {
                                                TypeKind::Enum(et) => et
                                                    .variants
                                                    .iter()
                                                    .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                                    .map(|v| v.fields[0].ty),
                                                _ => None,
                                            }
                                        }
                                        && block.tail.as_deref().is_some_and(|t| {
                                            matches!(
                                                &t.kind,
                                                ExprKind::MethodCall { args, .. }
                                                    if args.iter().any(|a| is_var_path(a, name))
                                            )
                                        })
                                    {
                                        // Infer local `serde` Visitor structs like
                                        // `let visitor = VecVisitor { marker: PhantomData }; deserializer.deserialize_seq(visitor)`
                                        // by unifying `impl<T> Visitor for VecVisitor<T> { type Value = Vec<T>; }`
                                        // against the enclosing `Result<Vec<Concrete>, E>` Ok type.
                                        let sl_name =
                                            self.sema.generic_types[sl_gid.0 as usize].name.clone();
                                        let n_ti = self.sema.trait_impls.len();
                                        for ti in 0..n_ti {
                                            let imp = &self.sema.trait_impls[ti];
                                            let TypeExprKind::Path {
                                                segs: tsegs,
                                                args: targs,
                                            } = &imp.block.target.kind
                                            else {
                                                continue;
                                            };
                                            if tsegs.last().map(String::as_str)
                                                != Some(sl_name.as_str())
                                                || targs.is_empty()
                                            {
                                                continue;
                                            }
                                            let Some(val_te) =
                                                imp.block.items.iter().find_map(|it| {
                                                    match &it.kind {
                                                        ItemKind::TypeAlias {
                                                            name: an,
                                                            ty,
                                                            ..
                                                        } if an == "Value" => Some(ty.clone()),
                                                        _ => None,
                                                    }
                                                })
                                            else {
                                                continue;
                                            };
                                            let imp_mod = imp.mod_id;
                                            let imp_gens = imp.block.generics.clone();
                                            let imp_target = imp.block.target.clone();
                                            let mut inf_t = BTreeMap::new();
                                            let mut inf_c = BTreeMap::new();
                                            self.sema.unify_type_expr(
                                                &val_te, ret_ok, &imp_gens, &mut inf_t, &mut inf_c,
                                                imp_mod, None,
                                            );
                                            if let Some(inst) = self.try_resolve_under(
                                                &imp_target,
                                                imp_mod,
                                                None,
                                                None,
                                                &inf_t,
                                                &inf_c,
                                            ) {
                                                hint_ty = Some(inst);
                                                break;
                                            }
                                        }
                                    }
                                    if hint_ty.is_none() {
                                        iter_item_hint = self.infer_iter_item_hint_from_uses(
                                            name,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        );
                                        if let Some(ih) = iter_item_hint
                                            && let ExprKind::MethodCall { args: margs, .. } =
                                                &ie.kind
                                            && let Some(Expr {
                                                kind: ExprKind::Closure { body: cbody, .. },
                                                ..
                                            }) = margs.last()
                                        {
                                            let mut ctail = cbody.as_ref();
                                            while let ExprKind::Block { block: cb, .. } =
                                                &ctail.kind
                                            {
                                                if let Some(t) = cb.tail.as_deref() {
                                                    ctail = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            if let ExprKind::MethodCall {
                                                method: cm,
                                                ty_args: cta,
                                                args: ca,
                                                ..
                                            } = &ctail.kind
                                                && cm == "collect"
                                                && ca.is_empty()
                                                && cta.len() == 1
                                                && let GenericArg::Type(TypeExpr {
                                                    kind:
                                                        TypeExprKind::Path {
                                                            segs: csegs,
                                                            args: cpa,
                                                        },
                                                    ..
                                                }) = &cta[0]
                                                && cpa.len() == 1
                                                && matches!(
                                                    &cpa[0],
                                                    GenericArg::Type(t) if type_expr_has_infer(t)
                                                )
                                                && let Some(cgid) = self
                                                    .sema
                                                    .resolve_generic_type_path(csegs, self.mod_id)
                                                && self.sema.generic_types[cgid.0 as usize]
                                                    .generics
                                                    .len()
                                                    == 1
                                                && let Ok(cty) =
                                                    self.sema.instantiate_generic_type_mono(
                                                        cgid,
                                                        vec![MonoArg::Type(ih)],
                                                        ie.span,
                                                    )
                                            {
                                                hint_ty = Some(cty);
                                            }
                                        }
                                        if let Some(ih) = iter_item_hint
                                            && hint_ty.is_none()
                                            && !self.sema.types.is_unsized(ih)
                                            && matches!(
                                                &ie.kind,
                                                ExprKind::MethodCall { method: cm, args: ca, .. }
                                                    if cm == "collect" && ca.is_empty()
                                            )
                                            && let Some(pt) = partial_ann
                                            && let TypeExprKind::Path {
                                                segs: psegs,
                                                args: pa,
                                            } = &pt.kind
                                            && pa.len() == 1
                                            && matches!(
                                                &pa[0],
                                                GenericArg::Type(t) if type_expr_has_infer(t)
                                            )
                                            && let Some(raw_cgid) = self
                                                .sema
                                                .resolve_generic_type_path(psegs, self.mod_id)
                                            && let cgid = self.unwrap_generic_type_alias(raw_cgid)
                                            && self.sema.generic_types[cgid.0 as usize]
                                                .generics
                                                .iter()
                                                .filter(|g| {
                                                    matches!(
                                                        g,
                                                        GenericParam::Type { default: None, .. }
                                                    )
                                                })
                                                .count()
                                                == 1
                                            && let Ok(cty) =
                                                self.sema.instantiate_generic_type_mono(
                                                    raw_cgid,
                                                    vec![MonoArg::Type(ih)],
                                                    ie.span,
                                                )
                                        {
                                            hint_ty = Some(cty);
                                        }
                                    }
                                    if hint_ty.is_none() {
                                        // `let term = if ... { recv.map_bound(|ty| ty.into()) } else { ... };
                                        //  let instantiated = term.instantiate(tcx, args); ...`:
                                        // infer `term`'s concrete generic type from `instantiated`'s use.
                                        fn extract_map_bound_recv(e: &Expr) -> Option<&Expr> {
                                            match &e.kind {
                                                ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args,
                                                    ..
                                                } if matches!(
                                                    method.as_str(),
                                                    "map_bound" | "map_bound_ref"
                                                ) && args.len() == 1 =>
                                                {
                                                    Some(receiver.as_ref())
                                                }
                                                ExprKind::Block { block, .. } => block
                                                    .tail
                                                    .as_deref()
                                                    .and_then(extract_map_bound_recv),
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                }
                                                | ExprKind::IfLet {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => then_blk
                                                    .tail
                                                    .as_deref()
                                                    .and_then(extract_map_bound_recv)
                                                    .or_else(|| {
                                                        else_expr
                                                            .as_deref()
                                                            .and_then(extract_map_bound_recv)
                                                    }),
                                                ExprKind::Match { arms, .. } => arms
                                                    .iter()
                                                    .find_map(|a| extract_map_bound_recv(&a.body)),
                                                _ => None,
                                            }
                                        }
                                        if let Some(mb_recv) = extract_map_bound_recv(ie)
                                            && let Some(rty) = self.quick_infer_expr_ty(mb_recv)
                                            && let Some((eb_gid, _)) =
                                                self.sema.mono_type_origin.get(&rty).cloned()
                                        {
                                            let eb_gid = self.unwrap_generic_type_alias(eb_gid);
                                            for (ri, rst) in rem.iter().enumerate() {
                                                if let StmtKind::Let {
                                                    pat: rpat,
                                                    init:
                                                        Some(Expr {
                                                            kind:
                                                                ExprKind::MethodCall {
                                                                    receiver: rrecv,
                                                                    method: rmeth,
                                                                    ..
                                                                },
                                                            ..
                                                        }),
                                                    ..
                                                } = &rst.kind
                                                    && is_var_path(rrecv, name)
                                                    && let PatKind::Ident {
                                                        name: out_var,
                                                        subpat: None,
                                                        ..
                                                    } = &rpat.kind
                                                    && let Some(out_ty) = self.infer_local_hint(
                                                        out_var,
                                                        &rem[ri + 1..],
                                                        block.tail.as_deref(),
                                                        expected,
                                                    )
                                                {
                                                    self.sema.sync_generic_impl_index();
                                                    let cand_gis = self
                                                        .sema
                                                        .generic_impls_by_gid
                                                        .get(&eb_gid)
                                                        .cloned()
                                                        .unwrap_or_default();
                                                    for idx in cand_gis {
                                                        let imp_block = self.sema.generic_impls
                                                            [idx]
                                                            .block
                                                            .clone();
                                                        let imp_mod =
                                                            self.sema.generic_impls[idx].mod_id;
                                                        for it in &imp_block.items {
                                                            if let ItemKind::Fn(f) = &it.kind
                                                                && f.name == *rmeth
                                                                && let Some(ret_te) = &f.ret
                                                            {
                                                                let mut inf_t = BTreeMap::new();
                                                                let mut inf_c = BTreeMap::new();
                                                                self.sema.unify_type_expr(
                                                                    ret_te,
                                                                    out_ty,
                                                                    &imp_block.generics,
                                                                    &mut inf_t,
                                                                    &mut inf_c,
                                                                    imp_mod,
                                                                    None,
                                                                );
                                                                if let Some(target_ty) = self
                                                                    .try_resolve_under(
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
                                                                        .is_some_and(|(og, _)| {
                                                                            *og == eb_gid
                                                                        })
                                                                {
                                                                    hint_ty = Some(target_ty);
                                                                    break;
                                                                }
                                                            }
                                                        }
                                                        if hint_ty.is_some() {
                                                            break;
                                                        }
                                                    }
                                                }
                                                if hint_ty.is_some() {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    if hint_ty.is_none()
                                        && let Some(tt) = self.infer_then_generic_tuple_hint(
                                            name,
                                            ie,
                                            rem,
                                            block.tail.as_deref(),
                                        )
                                    {
                                        hint_ty = Some(tt);
                                    }
                                }
                            }
                        } else if ann_ty.is_none()
                            && let Some((ref_mut_opt, path, pat_targs)) = match &pat.kind {
                                PatKind::Struct { path, ty_args, .. } => {
                                    Some((None, path.as_slice(), ty_args.as_slice()))
                                }
                                PatKind::TupleStruct { path, .. } => {
                                    Some((None, path.as_slice(), &[][..]))
                                }
                                PatKind::Ref { mutable, inner } => match &inner.kind {
                                    PatKind::Struct { path, ty_args, .. } => {
                                        Some((Some(*mutable), path.as_slice(), ty_args.as_slice()))
                                    }
                                    PatKind::TupleStruct { path, .. } => {
                                        Some((Some(*mutable), path.as_slice(), &[][..]))
                                    }
                                    _ => None,
                                },
                                _ => None,
                            }
                            && let Some(ie) = init
                            && (expr_needs_inference_hint(ie)
                                || self.expr_has_unbound_generic_ret(ie))
                        {
                            hint_ty = if !pat_targs.is_empty() {
                                let te = TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: path.to_vec(),
                                        args: pat_targs.to_vec(),
                                    },
                                    span: pat.span,
                                };
                                self.sema.resolve_type(&te, self.mod_id, self.self_ty).ok()
                            } else {
                                self.sema
                                    .resolve_type_path(path, self.mod_id, self.self_ty)
                                    .or_else(|| {
                                        self.sema
                                            .resolve_enum_variant_path(
                                                path,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .map(|(ety, _)| ety)
                                    })
                            }
                            .map(|ty| match ref_mut_opt {
                                Some(m) => self.sema.types.intern_ref(m, ty),
                                None => ty,
                            });
                        } else if ann_ty.is_none()
                            && let PatKind::Tuple { elems, .. } = &pat.kind
                            && let Some(ie) = init
                        {
                            let rem = &block.stmts[stmt_idx + 1..];
                            if elems.is_empty() {
                                hint_ty = Some(TY_UNIT);
                            } else if elems.len() == 2
                                && let PatKind::Ident {
                                    name: tx_name,
                                    subpat: None,
                                    ..
                                } = &elems[0].kind
                            {
                                let rx_name = match &elems[1].kind {
                                    PatKind::Ident {
                                        name, subpat: None, ..
                                    } => Some(name.as_str()),
                                    _ => None,
                                };
                                hint_ty = self.infer_channel_ctor_hint(
                                    tx_name,
                                    rx_name,
                                    ie,
                                    rem,
                                    block.tail.as_deref(),
                                    expected,
                                );
                            }
                            if hint_ty.is_none()
                                && elems.len() == 2
                                && let ExprKind::MethodCall {
                                    receiver: chunk_recv,
                                    method: chunk_m,
                                    ty_args: chunk_ta,
                                    args: chunk_args,
                                } = &ie.kind
                                && chunk_ta.is_empty()
                                && chunk_args.is_empty()
                                && matches!(
                                    chunk_m.as_str(),
                                    "as_chunks"
                                        | "as_chunks_mut"
                                        | "as_rchunks"
                                        | "as_rchunks_mut"
                                        | "bp_as_chunks"
                                        | "bp_as_chunks_mut"
                                        | "bp_as_rchunks"
                                )
                            {
                                let is_rchunk = chunk_m.contains("rchunks");
                                let is_mut_c = chunk_m.ends_with("_mut");
                                let chunk_slot = if is_rchunk { 1 } else { 0 };
                                if let PatKind::Ident {
                                    name: cname,
                                    subpat: None,
                                    ..
                                } = &elems[chunk_slot].kind
                                    && let Some(raw_chunk_ty) = {
                                        let prev_ps =
                                            core::mem::replace(&mut self.hint_prefer_slice, true);
                                        let res = self.infer_local_hint(
                                            cname,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        );
                                        self.hint_prefer_slice = prev_ps;
                                        res
                                    }
                                {
                                    let inner_sl = self
                                        .sema
                                        .types
                                        .deref_inner(raw_chunk_ty)
                                        .unwrap_or(raw_chunk_ty);
                                    if let TypeKind::Slice(arr_ty) = *self.sema.types.get(inner_sl)
                                        && let TypeKind::Array {
                                            elem: base_elem, ..
                                        } = *self.sema.types.get(arr_ty)
                                    {
                                        let chunks_ref =
                                            self.sema.types.intern_ref(is_mut_c, inner_sl);
                                        let rem_sl = self.sema.types.intern_slice(base_elem);
                                        let rem_ref = self.sema.types.intern_ref(is_mut_c, rem_sl);
                                        hint_ty = Some(if is_rchunk {
                                            self.sema.types.intern_tuple(vec![rem_ref, chunks_ref])
                                        } else {
                                            self.sema.types.intern_tuple(vec![chunks_ref, rem_ref])
                                        });
                                        let _ = chunk_recv;
                                    }
                                }
                            }
                            // Infer generic tuple-returning method/fn calls like
                            // `let (read, write) = ctx.new_var();` (`-> (ReadVar<T>, WriteVar<T>)`)
                            // by scanning subsequent uses of each bound tuple element.
                            if hint_ty.is_none()
                                && elems.len() >= 2
                                && self.expr_has_unbound_generic_ret(ie)
                            {
                                let tuple_sig = match &ie.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        ty_args,
                                        args,
                                    } if ty_args.is_empty() => {
                                        self.quick_infer_expr_ty(receiver).and_then(|rty_raw| {
                                            let rty = self
                                                .sema
                                                .types
                                                .deref_inner(rty_raw)
                                                .unwrap_or(rty_raw);
                                            let (_, imp_subst, fdecl, _, fn_mod, _) =
                                                self.sema.find_generic_impl_method(rty, method)?;
                                            if fdecl.generics.is_empty()
                                                || fdecl.params.len() != args.len() + 1
                                            {
                                                return None;
                                            }
                                            let ret_te = fdecl.ret.clone()?;
                                            Some((
                                                fn_mod,
                                                Some(rty),
                                                Some(imp_subst),
                                                fdecl.generics.clone(),
                                                ret_te,
                                            ))
                                        })
                                    }
                                    ExprKind::Call { callee, args } => {
                                        if let ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } = &callee.kind
                                            && parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && let Some(gfid) =
                                                self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                        {
                                            let gf = &self.sema.generic_fns[gfid.0 as usize];
                                            if !gf.decl.generics.is_empty()
                                                && gf.decl.params.len() == args.len()
                                            {
                                                gf.decl.ret.clone().map(|ret_te| {
                                                    (
                                                        gf.mod_id,
                                                        None,
                                                        None,
                                                        gf.decl.generics.clone(),
                                                        ret_te,
                                                    )
                                                })
                                            } else {
                                                None
                                            }
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                };
                                if let Some((tpl_mod, tpl_self, imp_subst, fgens, ret_te)) =
                                    tuple_sig
                                    && let TypeExprKind::Tuple(ref ret_elems) = ret_te.kind
                                    && ret_elems.len() == elems.len()
                                {
                                    let mut inf_t = BTreeMap::new();
                                    let mut inf_c = BTreeMap::new();
                                    for (pat_el, ret_el) in elems.iter().zip(ret_elems.iter()) {
                                        let PatKind::Ident {
                                            name: ename,
                                            subpat: None,
                                            ..
                                        } = &pat_el.kind
                                        else {
                                            continue;
                                        };
                                        let slot_gid = match &ret_el.kind {
                                            TypeExprKind::Path { segs, .. } => self
                                                .sema
                                                .resolve_generic_type_path(segs, tpl_mod)
                                                .map(|g| self.unwrap_generic_type_alias(g)),
                                            _ => None,
                                        };
                                        let saved_tgid =
                                            core::mem::replace(&mut self.hint_target_gid, slot_gid);
                                        let ehint = self.infer_local_hint(
                                            ename,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        );
                                        self.hint_target_gid = saved_tgid;
                                        if let Some(ety) = ehint {
                                            self.sema.unify_type_expr(
                                                ret_el, ety, &fgens, &mut inf_t, &mut inf_c,
                                                tpl_mod, tpl_self,
                                            );
                                            if let Some(resolved) = self.try_resolve_under(
                                                &ret_te,
                                                tpl_mod,
                                                tpl_self,
                                                imp_subst.as_ref(),
                                                &inf_t,
                                                &inf_c,
                                            ) {
                                                hint_ty = Some(resolved);
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            let tuple_exprs = match &ie.kind {
                                ExprKind::Tuple(es) if es.len() == elems.len() => {
                                    Some(es.as_slice())
                                }
                                _ => None,
                            };
                            let branch_tuple_needs_hint = {
                                fn elem_needs_hint_in_block(
                                    this: &mut BodyChecker<'_>,
                                    x: &Expr,
                                    blk_stmts: &[Stmt],
                                ) -> bool {
                                    if is_untyped_int_expr(x)
                                        || is_untyped_float_expr(x)
                                        || expr_needs_inference_hint(x)
                                        || this.expr_has_unbound_generic_ret(x)
                                    {
                                        return true;
                                    }
                                    if let ExprKind::Tuple(es) = &x.kind {
                                        return es
                                            .iter()
                                            .any(|e| elem_needs_hint_in_block(this, e, blk_stmts));
                                    }
                                    if let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &x.kind
                                        && segs.len() == 1
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                    {
                                        let vname = &segs[0];
                                        return blk_stmts.iter().any(|st| {
                                        matches!(
                                            &st.kind,
                                            StmtKind::Let {
                                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                                ty: None,
                                                init: Some(le),
                                                ..
                                            } if name == vname
                                                && (is_untyped_int_expr(le)
                                                    || is_untyped_float_expr(le)
                                                    || expr_needs_inference_hint(le)
                                                    || this.expr_has_unbound_generic_ret(le)
                                                    || this.expr_branches_have_unbound_generic(le))
                                        )
                                    });
                                    }
                                    false
                                }
                                fn expr_branch_tuple_needs_hint(
                                    this: &mut BodyChecker<'_>,
                                    e: &Expr,
                                    arity: usize,
                                    blk_stmts: &[Stmt],
                                ) -> bool {
                                    match &e.kind {
                                        ExprKind::Tuple(es) if es.len() == arity => es
                                            .iter()
                                            .any(|x| elem_needs_hint_in_block(this, x, blk_stmts)),
                                        ExprKind::Block { block, .. } => {
                                            block.tail.as_deref().is_some_and(|t| {
                                                expr_branch_tuple_needs_hint(
                                                    this,
                                                    t,
                                                    arity,
                                                    &block.stmts,
                                                )
                                            })
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        }
                                        | ExprKind::IfLet {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => {
                                            then_blk.tail.as_deref().is_some_and(|t| {
                                                expr_branch_tuple_needs_hint(
                                                    this,
                                                    t,
                                                    arity,
                                                    &then_blk.stmts,
                                                )
                                            }) || else_expr.as_deref().is_some_and(|ee| {
                                                expr_branch_tuple_needs_hint(
                                                    this, ee, arity, blk_stmts,
                                                )
                                            })
                                        }
                                        ExprKind::Match { arms, .. } => arms.iter().any(|a| {
                                            expr_branch_tuple_needs_hint(
                                                this, &a.body, arity, blk_stmts,
                                            )
                                        }),
                                        _ => false,
                                    }
                                }
                                matches!(
                                    ie.kind,
                                    ExprKind::If { .. }
                                        | ExprKind::IfLet { .. }
                                        | ExprKind::Match { .. }
                                        | ExprKind::Block { .. }
                                ) && expr_branch_tuple_needs_hint(self, ie, elems.len(), &[])
                            };
                            let tri_match_scrutinee = if let ExprKind::Match { scrutinee, arms } =
                            &ie.kind
                            && arms.len() == 2
                            && arms.iter().any(|a| {
                                matches!(
                                    &a.pat.kind,
                                    PatKind::TupleStruct { path, elems: pe, .. }
                                        if path.last().map(String::as_str) == Some("Ok")
                                            && pe.len() == 1
                                            && matches!(&pe[0].kind, PatKind::Ident { name, .. } if is_var_path(&a.body, name))
                                )
                            })
                        {
                            Some(scrutinee.as_ref())
                        } else {
                            None
                        };
                            if hint_ty.is_none()
                                && !elems.is_empty()
                                && (tuple_exprs.is_some()
                                    || partial_ann.is_some()
                                    || branch_tuple_needs_hint
                                    || tri_match_scrutinee
                                        .is_some_and(|s| self.expr_has_unbound_generic_ret(s))
                                    || (!matches!(
                                        ie.kind,
                                        ExprKind::If { .. }
                                            | ExprKind::IfLet { .. }
                                            | ExprKind::Match { .. }
                                    ) && (expr_needs_inference_hint(ie)
                                        || self.expr_has_unbound_generic_ret(ie)))
                                    || self.expr_branches_have_unbound_generic(ie))
                            {
                                let mut inferred_elems: Vec<Option<TypeId>> =
                                    Vec::with_capacity(elems.len());
                                // Compute initializers' types BEFORE pushing sibling pattern
                                // bindings into `hint_env`, so `let (Some(a), Some(v)) = (a, v)`
                                // does not shadow outer `a`/`v` when inferring `&es[i]`.
                                let mut from_inits: Vec<Option<TypeId>> =
                                    if let Some(es) = tuple_exprs {
                                        es.iter().map(|e| self.quick_infer_expr_ty(e)).collect()
                                    } else {
                                        vec![None; elems.len()]
                                    };
                                let sib_mark = self.hint_env.len();
                                if let Some(es) = tuple_exprs {
                                    for ((subp, e), &et_opt) in
                                        elems.iter().zip(es.iter()).zip(from_inits.iter())
                                    {
                                        if !expr_needs_inference_hint(e)
                                            && let Some(et) = et_opt
                                        {
                                            self.push_pat_hint_bindings(subp, et, "");
                                        }
                                    }
                                } else if let ExprKind::If { cond, then_blk, .. } = &ie.kind
                                    && let Some(Expr {
                                        kind: ExprKind::Tuple(es),
                                        ..
                                    }) = then_blk.tail.as_deref()
                                    && es.len() == elems.len()
                                {
                                    let then_mark = self.hint_env.len();
                                    if ast_util::expr_contains_let(cond) {
                                        self.push_cond_let_bindings(cond, "");
                                    }
                                    for st in &then_blk.stmts {
                                        if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                            let bty = ty
                                                .as_ref()
                                                .filter(|te| !type_expr_has_infer(te))
                                                .and_then(|te| {
                                                    self.sema
                                                        .resolve_type(te, self.mod_id, self.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    init.as_ref()
                                                        .and_then(|ie| self.quick_infer_expr_ty(ie))
                                                });
                                            if let Some(bt) = bty {
                                                self.push_pat_hint_bindings(pat, bt, "");
                                            } else {
                                                self.push_pat_shadow_none(pat, "");
                                            }
                                        }
                                    }
                                    let mut inferred_then = vec![None; es.len()];
                                    for (j, e) in es.iter().enumerate() {
                                        if (!expr_needs_inference_hint(e)
                                            || matches!(&e.kind, ExprKind::Call { args, .. } if !args.is_empty()))
                                            && !is_untyped_int_expr(e)
                                            && !is_untyped_float_expr(e)
                                        {
                                            inferred_then[j] = self.quick_infer_expr_ty(e);
                                        }
                                    }
                                    self.hint_env.truncate(then_mark);
                                    for (j, (subp, et_opt)) in
                                        elems.iter().zip(inferred_then).enumerate()
                                    {
                                        if let Some(et) = et_opt {
                                            self.push_pat_hint_bindings(subp, et, "");
                                            let is_arr_ref =
                                                self.sema.types.deref_inner(et).is_some_and(
                                                    |inner| {
                                                        matches!(
                                                            self.sema.types.get(inner),
                                                            TypeKind::Array { .. }
                                                        )
                                                    },
                                                );
                                            if et != TY_NEVER && !is_arr_ref {
                                                from_inits[j] = Some(et);
                                            }
                                        }
                                    }
                                } else if let ExprKind::IfLet {
                                    pat: ilpat,
                                    scrutinee,
                                    then_blk,
                                    ..
                                } = &ie.kind
                                    && let Some(Expr {
                                        kind: ExprKind::Tuple(es),
                                        ..
                                    }) = then_blk.tail.as_deref()
                                    && es.len() == elems.len()
                                {
                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                    let then_mark = self.hint_env.len();
                                    if let Some(st) = sty {
                                        self.push_pat_hint_bindings(ilpat, st, "");
                                    } else {
                                        self.push_pat_shadow_none(ilpat, "");
                                    }
                                    for st in &then_blk.stmts {
                                        if let StmtKind::Let { pat, ty, init, .. } = &st.kind {
                                            let bty = ty
                                                .as_ref()
                                                .filter(|te| !type_expr_has_infer(te))
                                                .and_then(|te| {
                                                    self.sema
                                                        .resolve_type(te, self.mod_id, self.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| {
                                                    init.as_ref()
                                                        .and_then(|ie| self.quick_infer_expr_ty(ie))
                                                });
                                            if let Some(bt) = bty {
                                                self.push_pat_hint_bindings(pat, bt, "");
                                            } else {
                                                self.push_pat_shadow_none(pat, "");
                                            }
                                        }
                                    }
                                    let mut inferred_then = vec![None; es.len()];
                                    for (j, e) in es.iter().enumerate() {
                                        if (!expr_needs_inference_hint(e)
                                            || matches!(&e.kind, ExprKind::Call { args, .. } if !args.is_empty()))
                                            && !is_untyped_int_expr(e)
                                            && !is_untyped_float_expr(e)
                                        {
                                            inferred_then[j] = self.quick_infer_expr_ty(e);
                                        }
                                    }
                                    self.hint_env.truncate(then_mark);
                                    for (j, (subp, et_opt)) in
                                        elems.iter().zip(inferred_then).enumerate()
                                    {
                                        if let Some(et) = et_opt {
                                            self.push_pat_hint_bindings(subp, et, "");
                                            let is_arr_ref =
                                                self.sema.types.deref_inner(et).is_some_and(
                                                    |inner| {
                                                        matches!(
                                                            self.sema.types.get(inner),
                                                            TypeKind::Array { .. }
                                                        )
                                                    },
                                                );
                                            if et != TY_NEVER && !is_arr_ref {
                                                from_inits[j] = Some(et);
                                            }
                                        }
                                    }
                                }
                                let partial_tup_tes: Option<&[TypeExpr]> =
                                    partial_ann.and_then(|pt| {
                                        if let TypeExprKind::Tuple(tes) = &pt.kind
                                            && tes.len() == elems.len()
                                        {
                                            Some(tes.as_slice())
                                        } else {
                                            None
                                        }
                                    });
                                let tup_ret_gids: Option<Vec<Option<GenericTypeId>>> =
                                    if tuple_exprs.is_none()
                                        && let ExprKind::Call { callee, .. } = &ie.kind
                                        && let ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } = &callee.kind
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                        && let tpl = &self.sema.generic_fns[gfid.0 as usize]
                                        && let Some(TypeExpr {
                                            kind: TypeExprKind::Tuple(rtes),
                                            ..
                                        }) = &tpl.decl.ret
                                        && rtes.len() == elems.len()
                                    {
                                        let rmod = tpl.mod_id;
                                        let rtes_owned = rtes.clone();
                                        Some(
                                            rtes_owned
                                                .iter()
                                                .map(|rte| match &rte.kind {
                                                    TypeExprKind::Path { segs: rsegs, .. } => self
                                                        .sema
                                                        .resolve_generic_type_path(rsegs, rmod)
                                                        .map(|g| self.unwrap_generic_type_alias(g)),
                                                    _ => None,
                                                })
                                                .collect(),
                                        )
                                    } else {
                                        None
                                    };
                                for (i, subp) in elems.iter().enumerate() {
                                    let from_partial = partial_tup_tes
                                        .and_then(|tes| tes.get(i))
                                        .filter(|te| !type_expr_has_infer(te))
                                        .and_then(|te| {
                                            self.sema
                                                .resolve_type(te, self.mod_id, self.self_ty)
                                                .ok()
                                        })
                                        .or_else(|| {
                                            if matches!(&subp.kind, PatKind::Tuple { elems: te, .. } if te.is_empty()) {
                                                return Some(TY_UNIT);
                                            }
                                            let (ref_mut_opt, path, pat_targs) = match &subp.kind {
                                                PatKind::Struct { path, ty_args, .. } => {
                                                    (None, path.as_slice(), ty_args.as_slice())
                                                }
                                                PatKind::TupleStruct { path, .. } => {
                                                    (None, path.as_slice(), &[][..])
                                                }
                                                PatKind::Ref { mutable, inner } => match &inner.kind {
                                                    PatKind::Struct { path, ty_args, .. } => (
                                                        Some(*mutable),
                                                        path.as_slice(),
                                                        ty_args.as_slice(),
                                                    ),
                                                    PatKind::TupleStruct { path, .. } => {
                                                        (Some(*mutable), path.as_slice(), &[][..])
                                                    }
                                                    _ => return None,
                                                },
                                                _ => return None,
                                            };
                                            let base_ty = if !pat_targs.is_empty() {
                                                let te = TypeExpr {
                                                    kind: TypeExprKind::Path {
                                                        segs: path.to_vec(),
                                                        args: pat_targs.to_vec(),
                                                    },
                                                    span: subp.span,
                                                };
                                                self.sema
                                                    .resolve_type(&te, self.mod_id, self.self_ty)
                                                    .ok()?
                                            } else {
                                                self.sema
                                                    .resolve_type_path(
                                                        path,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    .or_else(|| {
                                                        self.sema
                                                            .resolve_enum_variant_path(
                                                                path,
                                                                self.mod_id,
                                                                self.self_ty,
                                                            )
                                                            .map(|(ety, _)| ety)
                                                    })?
                                            };
                                            Some(match ref_mut_opt {
                                                Some(m) => self.sema.types.intern_ref(m, base_ty),
                                                None => base_ty,
                                            })
                                        });
                                    let from_use = from_partial.or_else(|| {
                                        if let PatKind::Ident {
                                            name, subpat: None, ..
                                        } = &subp.kind
                                        {
                                            let prev_tgid = self.hint_target_gid;
                                            if let Some(slot_gid) = tup_ret_gids
                                                .as_ref()
                                                .and_then(|gs| gs.get(i))
                                                .copied()
                                                .flatten()
                                            {
                                                self.hint_target_gid = Some(slot_gid);
                                            } else if let Some(TypeExpr {
                                                kind: TypeExprKind::Path { segs: pt_segs, .. },
                                                ..
                                            }) =
                                                partial_tup_tes.and_then(|tes| tes.get(i))
                                                && let Some(pt_gid) = self
                                                    .sema
                                                    .resolve_generic_type_path(pt_segs, self.mod_id)
                                            {
                                                self.hint_target_gid =
                                                    Some(self.unwrap_generic_type_alias(pt_gid));
                                            } else if let ExprKind::If {
                                                then_blk,
                                                else_expr: Some(eb),
                                                ..
                                            }
                                            | ExprKind::IfLet {
                                                then_blk,
                                                else_expr: Some(eb),
                                                ..
                                            } = &ie.kind
                                                && [
                                                    then_blk.tail.as_deref(),
                                                    match &eb.kind {
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref()
                                                        }
                                                        _ => Some(eb.as_ref()),
                                                    },
                                                ]
                                                .into_iter()
                                                .flatten()
                                                .any(|t| {
                                                    if let ExprKind::Tuple(es) = &t.kind
                                                        && let Some(ej) = es.get(i)
                                                    {
                                                        self.extract_unannotated_ctor_gid(ej)
                                                            == self.sema.core_vec_gid()
                                                    } else {
                                                        false
                                                    }
                                                })
                                            {
                                                self.hint_target_gid = self.sema.core_vec_gid();
                                            } else if let ExprKind::Match { arms, .. } = &ie.kind
                                                && arms.iter().any(|arm| {
                                                    let tail = match &arm.body.kind {
                                                        ExprKind::Block { block, .. } => {
                                                            block.tail.as_deref()
                                                        }
                                                        _ => Some(&arm.body),
                                                    };
                                                    tail.and_then(|t| match &t.kind {
                                                        ExprKind::Tuple(es) => es.get(i),
                                                        _ => None,
                                                    })
                                                    .is_some_and(|ej| {
                                                        self.extract_unannotated_ctor_gid(ej)
                                                            == self.sema.core_vec_gid()
                                                    })
                                                })
                                            {
                                                self.hint_target_gid = self.sema.core_vec_gid();
                                            } else if let ExprKind::MethodCall {
                                                receiver,
                                                method,
                                                args,
                                                ..
                                            } = &ie.kind
                                            {
                                                if method == "unzip"
                                                    && args.is_empty()
                                                    && matches!(
                                                        &receiver.kind,
                                                        ExprKind::MethodCall { method: tm, args: ta, .. }
                                                            if tm == "then" && ta.len() == 1
                                                    )
                                                {
                                                    self.hint_target_gid =
                                                        self.sema.core_option_gid();
                                                } else if let Some(raw_rty) =
                                                    self.quick_infer_expr_ty(receiver)
                                                {
                                                    let rty = self
                                                        .sema
                                                        .types
                                                        .deref_inner(raw_rty)
                                                        .unwrap_or(raw_rty);
                                                    if let Some((_, _, fdecl, _, fn_mod, _)) = self
                                                        .sema
                                                        .find_generic_impl_method(rty, method)
                                                        && let Some(ret_te) = &fdecl.ret
                                                        && let TypeExprKind::Tuple(tes) =
                                                            &ret_te.kind
                                                        && let Some(TypeExpr {
                                                            kind:
                                                                TypeExprKind::Path { segs, .. },
                                                            ..
                                                        }) = tes.get(i)
                                                        && let Some(g) = self
                                                            .sema
                                                            .resolve_generic_type_path(segs, fn_mod)
                                                    {
                                                        self.hint_target_gid =
                                                            Some(self.unwrap_generic_type_alias(g));
                                                    }
                                                }
                                            }
                                            let prev_opt_arr_len = self.hint_option_array_len;
                                            self.hint_option_array_len = {
                                                let slot_some_arr_len = |t: &Expr| -> Option<u64> {
                                                    let ExprKind::Tuple(es) = &t.kind else {
                                                        return None;
                                                    };
                                                    let ej = es.get(i)?;
                                                    let ExprKind::Call { callee, args } = &ej.kind
                                                    else {
                                                        return None;
                                                    };
                                                    if args.len() != 1 {
                                                        return None;
                                                    }
                                                    if !matches!(
                                                        &callee.kind,
                                                        ExprKind::Path { segs, .. }
                                                            if segs.last().map(String::as_str)
                                                                == Some("Some")
                                                    ) {
                                                        return None;
                                                    }
                                                    match &args[0].kind {
                                                        ExprKind::Array(aes) => {
                                                            Some(aes.len() as u64)
                                                        }
                                                        _ => None,
                                                    }
                                                };
                                                match &ie.kind {
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    }
                                                    | ExprKind::IfLet {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(slot_some_arr_len)
                                                        .or_else(|| {
                                                            else_expr.as_deref().and_then(|eb| {
                                                                let et = match &eb.kind {
                                                                    ExprKind::Block {
                                                                        block,
                                                                        ..
                                                                    } => block.tail.as_deref(),
                                                                    _ => Some(eb),
                                                                };
                                                                et.and_then(slot_some_arr_len)
                                                            })
                                                        }),
                                                    _ => None,
                                                }
                                            };
                                            let res = tuple_exprs
                                                .and_then(|es| {
                                                    self.infer_collection_ctor_hint(
                                                        name,
                                                        &es[i],
                                                        rem,
                                                        block.tail.as_deref(),
                                                        expected,
                                                        false,
                                                    )
                                                })
                                                .or_else(|| {
                                                    self.infer_local_hint(
                                                        name,
                                                        rem,
                                                        block.tail.as_deref(),
                                                        expected,
                                                    )
                                                })
                                                .or_else(|| {
                                                    if expected.is_some() {
                                                        return None;
                                                    }
                                                    let (pr_mod, pr_te, pr_sub) =
                                                        self.partial_rpit_ret.clone()?;
                                                    let tail = block.tail.as_deref()?;
                                                    let (umod, exp_pr) = self
                                                        .expand_type_alias_for_unify(pr_mod, pr_te);
                                                    let (inner_expr, inner_te) = match (
                                                        &tail.kind,
                                                        &exp_pr.kind,
                                                    ) {
                                                        (
                                                            ExprKind::Call { callee, args },
                                                            TypeExprKind::Path {
                                                                segs: rsegs,
                                                                args: rargs,
                                                            },
                                                        ) if args.len() == 1
                                                            && matches!(
                                                                &callee.kind,
                                                                ExprKind::Path { segs, .. }
                                                                    if matches!(
                                                                        segs.last()
                                                                            .map(String::as_str),
                                                                        Some("Ok" | "Some")
                                                                    )
                                                            )
                                                            && matches!(
                                                                rsegs.last().map(String::as_str),
                                                                Some("Result" | "Option")
                                                            )
                                                            && let Some(GenericArg::Type(
                                                                ok_te,
                                                            )) = rargs.first() =>
                                                        {
                                                            (&args[0], ok_te)
                                                        }
                                                        _ => (tail, &exp_pr),
                                                    };
                                                    if let (
                                                        ExprKind::Tuple(tes),
                                                        TypeExprKind::Tuple(xtes),
                                                    ) = (&inner_expr.kind, &inner_te.kind)
                                                        && tes.len() == xtes.len()
                                                        && let Some(idx) = tes
                                                            .iter()
                                                            .position(|e| is_var_path(e, name))
                                                        && !type_expr_has_infer(&xtes[idx])
                                                        && !super::type_expr_has_impl_trait(
                                                            &xtes[idx],
                                                        )
                                                    {
                                                        let resolved = if let Some(ref s) = pr_sub {
                                                            self.sema.push_subst(s.clone());
                                                            let r = self
                                                                .sema
                                                                .resolve_type(
                                                                    &xtes[idx],
                                                                    umod,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                                .or_else(|| {
                                                                    (umod != pr_mod)
                                                                        .then(|| {
                                                                            self.sema
                                                                                .resolve_type(
                                                                                    &xtes[idx],
                                                                                    pr_mod,
                                                                                    self.self_ty,
                                                                                )
                                                                                .ok()
                                                                        })
                                                                        .flatten()
                                                                });
                                                            self.sema.pop_subst();
                                                            r
                                                        } else {
                                                            self.sema
                                                                .resolve_type(
                                                                    &xtes[idx],
                                                                    umod,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                                .or_else(|| {
                                                                    (umod != pr_mod)
                                                                        .then(|| {
                                                                            self.sema
                                                                                .resolve_type(
                                                                                    &xtes[idx],
                                                                                    pr_mod,
                                                                                    self.self_ty,
                                                                                )
                                                                                .ok()
                                                                        })
                                                                        .flatten()
                                                                })
                                                        };
                                                        return resolved;
                                                    }
                                                    None
                                                })
                                                .or_else(|| {
                                                    tuple_exprs.and_then(|es| {
                                                        self.infer_collection_ctor_hint(
                                                            name,
                                                            &es[i],
                                                            rem,
                                                            block.tail.as_deref(),
                                                            expected,
                                                            true,
                                                        )
                                                    })
                                                });
                                            self.hint_option_array_len = prev_opt_arr_len;
                                            self.hint_target_gid = prev_tgid;
                                            res
                                        } else {
                                            None
                                        }
                                    });
                                    let from_init = from_inits[i];
                                    let chosen = if let Some(es) = tuple_exprs {
                                        if is_untyped_int_expr(&es[i]) {
                                            from_use.filter(|&t| self.sema.types.is_int(t))
                                        } else if is_untyped_float_expr(&es[i]) {
                                            from_use.filter(|&t| self.sema.types.is_float(t))
                                        } else if let Some(ut) = from_use
                                            && let TypeKind::Slice(elem) = self
                                                .sema
                                                .types
                                                .get(self.sema.types.deref_inner(ut).unwrap_or(ut))
                                                .clone()
                                        {
                                            match &es[i].kind {
                                                ExprKind::Array(arr) => Some(
                                                    self.sema
                                                        .types
                                                        .intern_array(elem, arr.len() as u64),
                                                ),
                                                ExprKind::ArrayRepeat { count, .. } => self
                                                    .sema
                                                    .eval_const_expr(
                                                        count,
                                                        Some(TY_USIZE),
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    .ok()
                                                    .and_then(|(cv, _)| cv.as_i128())
                                                    .filter(|&n| n >= 0)
                                                    .map(|n| {
                                                        self.sema.types.intern_array(elem, n as u64)
                                                    }),
                                                _ => from_init.or(from_use),
                                            }
                                        } else {
                                            from_init.or(from_use)
                                        }
                                    } else {
                                        from_use.or(from_init)
                                    };
                                    let has_unsized_field = |t: TypeId| -> bool {
                                        if self.sema.types.is_unsized(t) {
                                            return true;
                                        }
                                        match self.sema.types.get(t) {
                                            TypeKind::Enum(et) => et.variants.iter().any(|v| {
                                                v.fields
                                                    .iter()
                                                    .any(|f| self.sema.types.is_unsized(f.ty))
                                            }),
                                            _ => false,
                                        }
                                    };
                                    inferred_elems.push(chosen.filter(|&t| !has_unsized_field(t)));
                                }
                                self.hint_env.truncate(sib_mark);
                                // For `let (a, b, c) = unsafe { slice.align_to() };` where `b` has
                                // inferred type `&[U]` / `&mut [U]`, fill `a` and `c` from `slice`.
                                if inferred_elems.len() == 3
                                    && inferred_elems[1].is_some()
                                    && (inferred_elems[0].is_none() || inferred_elems[2].is_none())
                                {
                                    let mut inner_ie = ie;
                                    while let ExprKind::Block { block: ib, .. } = &inner_ie.kind {
                                        if ib.stmts.is_empty()
                                            && let Some(t) = ib.tail.as_deref()
                                        {
                                            inner_ie = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let ExprKind::MethodCall {
                                        receiver: a_recv,
                                        method: a_m,
                                        ty_args: a_ta,
                                        args: a_args,
                                    } = &inner_ie.kind
                                        && matches!(a_m.as_str(), "align_to" | "align_to_mut")
                                        && a_ta.is_empty()
                                        && a_args.is_empty()
                                        && let Some(rty) = self.quick_infer_expr_ty(a_recv)
                                    {
                                        let is_mut_align = a_m == "align_to_mut";
                                        let elem_ty = self.sema.vec_elem_ty(rty).or_else(|| {
                                            let inner =
                                                self.sema.types.deref_inner(rty).unwrap_or(rty);
                                            match self.sema.types.get(inner) {
                                                TypeKind::Slice(e)
                                                | TypeKind::Array { elem: e, .. } => Some(*e),
                                                _ => None,
                                            }
                                        });
                                        if let Some(et) = elem_ty {
                                            let sl = self.sema.types.intern_slice(et);
                                            let sl_ref =
                                                self.sema.types.intern_ref(is_mut_align, sl);
                                            if inferred_elems[0].is_none() {
                                                inferred_elems[0] = Some(sl_ref);
                                            }
                                            if inferred_elems[2].is_none() {
                                                inferred_elems[2] = Some(sl_ref);
                                            }
                                        }
                                    }
                                }
                                if inferred_elems.iter().any(Option::is_some)
                                    && inferred_elems.iter().any(Option::is_none)
                                {
                                    let mut peeled_ie = ie;
                                    while let ExprKind::Block { block: ib, .. } = &peeled_ie.kind {
                                        if ib.stmts.is_empty()
                                            && let Some(t) = ib.tail.as_deref()
                                        {
                                            peeled_ie = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    let (mut call_expr, is_try) = match &peeled_ie.kind {
                                        ExprKind::Try(inner) => (inner.as_ref(), true),
                                        ExprKind::MethodCall {
                                            receiver, method, ..
                                        } if matches!(method.as_str(), "unwrap" | "expect") => {
                                            (receiver.as_ref(), true)
                                        }
                                        _ => {
                                            if let Some(scrut) = tri_match_scrutinee {
                                                (scrut, true)
                                            } else {
                                                (peeled_ie, false)
                                            }
                                        }
                                    };
                                    if is_try {
                                        while let ExprKind::MethodCall {
                                            receiver, method, ..
                                        } = &call_expr.kind
                                            && matches!(
                                                method.as_str(),
                                                "map_err" | "context" | "with_context"
                                            )
                                        {
                                            call_expr = receiver.as_ref();
                                        }
                                    }
                                    let is_await = if let ExprKind::Field {
                                        base,
                                        field: FieldName::Named(fnm),
                                    } = &call_expr.kind
                                        && fnm == "await"
                                    {
                                        call_expr = base.as_ref();
                                        true
                                    } else {
                                        false
                                    };
                                    if let ExprKind::MethodCall {
                                        receiver: m_recv,
                                        method: m_name,
                                        ty_args: m_ta,
                                        args: m_args,
                                    } = &call_expr.kind
                                        && let Some(raw_rty) = self.quick_infer_expr_ty(m_recv)
                                    {
                                        let rty =
                                            self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
                                        if let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                                            .sema
                                            .find_generic_impl_method(rty, m_name)
                                            .or_else(|| {
                                                self.sema.find_trait_impl_method(rty, m_name, None)
                                            })
                                            && let Some((unify_mod, tup_tes)) =
                                                fdecl.ret.as_ref().and_then(|ret_te| {
                                                    let eff_ret = if is_await {
                                                        match &ret_te.kind {
                                                            TypeExprKind::ImplTrait {
                                                                assoc_bounds,
                                                                ..
                                                            } => assoc_bounds.iter().find_map(
                                                                |(_, aname, ate)| {
                                                                    (aname == "Output")
                                                                        .then_some(ate.clone())
                                                                },
                                                            )?,
                                                            _ => ret_te.clone(),
                                                        }
                                                    } else {
                                                        ret_te.clone()
                                                    };
                                                    let (umod, exp_ret) = self
                                                        .expand_type_alias_for_unify(
                                                            fn_mod, eff_ret,
                                                        );
                                                    if is_try {
                                                        if let TypeExprKind::Path {
                                                            segs: rsegs,
                                                            args: rargs,
                                                        } = &exp_ret.kind
                                                            && matches!(
                                                                rsegs.last().map(String::as_str),
                                                                Some("Result" | "Option")
                                                            )
                                                            && (rargs.len() == 1
                                                                || rargs.len() == 2)
                                                            && let GenericArg::Type(ok_te) =
                                                                &rargs[0]
                                                            && let TypeExprKind::Tuple(tes) =
                                                                &ok_te.kind
                                                        {
                                                            Some((umod, tes.clone()))
                                                        } else {
                                                            None
                                                        }
                                                    } else if let TypeExprKind::Tuple(tes) =
                                                        &exp_ret.kind
                                                    {
                                                        Some((umod, tes.clone()))
                                                    } else {
                                                        None
                                                    }
                                                })
                                            && tup_tes.len() == inferred_elems.len()
                                        {
                                            let mut inf_t = BTreeMap::new();
                                            let mut inf_c = BTreeMap::new();
                                            for (gp, ga) in fdecl.generics.iter().zip(m_ta.iter()) {
                                                match (gp, ga) {
                                                    (
                                                        GenericParam::Type { name, .. },
                                                        GenericArg::Type(te),
                                                    ) if !type_expr_has_infer(te) => {
                                                        if let Ok(t) = self.sema.resolve_type(
                                                            te,
                                                            self.mod_id,
                                                            self.self_ty,
                                                        ) {
                                                            inf_t.insert(name.clone(), t);
                                                        }
                                                    }
                                                    (
                                                        GenericParam::Const {
                                                            name,
                                                            ty: cty_te,
                                                            ..
                                                        },
                                                        GenericArg::Const(ce),
                                                    ) => {
                                                        if let Ok(cty) = self.sema.resolve_type(
                                                            cty_te,
                                                            fn_mod,
                                                            Some(rty),
                                                        ) && let Ok((cv, _)) =
                                                            self.sema.eval_const_expr(
                                                                ce,
                                                                Some(cty),
                                                                self.mod_id,
                                                                self.self_ty,
                                                            )
                                                            && let Some(v) = cv.as_i128()
                                                        {
                                                            inf_c.insert(name.clone(), (v, cty));
                                                        }
                                                    }
                                                    _ => {}
                                                }
                                            }
                                            let typed_params: Vec<&TypeExpr> = fdecl
                                                .params
                                                .iter()
                                                .filter_map(|p| match p {
                                                    FnParam::Typed { ty, .. } => Some(ty),
                                                    _ => None,
                                                })
                                                .collect();
                                            for (ca, pte) in m_args.iter().zip(typed_params.iter())
                                            {
                                                if let Some(at) = self.quick_infer_expr_ty(ca) {
                                                    self.sema.unify_type_expr(
                                                        pte,
                                                        at,
                                                        &fdecl.generics,
                                                        &mut inf_t,
                                                        &mut inf_c,
                                                        fn_mod,
                                                        Some(rty),
                                                    );
                                                }
                                            }
                                            for (slot, rte) in
                                                inferred_elems.iter().zip(tup_tes.iter())
                                            {
                                                if let Some(st) = *slot {
                                                    let before = inf_t.len() + inf_c.len();
                                                    self.sema.unify_type_expr(
                                                        rte,
                                                        st,
                                                        &fdecl.generics,
                                                        &mut inf_t,
                                                        &mut inf_c,
                                                        fn_mod,
                                                        Some(rty),
                                                    );
                                                    if inf_t.len() + inf_c.len() == before
                                                        && unify_mod != fn_mod
                                                    {
                                                        self.sema.unify_type_expr(
                                                            rte,
                                                            st,
                                                            &fdecl.generics,
                                                            &mut inf_t,
                                                            &mut inf_c,
                                                            unify_mod,
                                                            Some(rty),
                                                        );
                                                    }
                                                }
                                            }
                                            for (slot, rte) in
                                                inferred_elems.iter_mut().zip(tup_tes.iter())
                                            {
                                                if slot.is_none()
                                                    && let Some(rt) = self
                                                        .try_resolve_under(
                                                            rte,
                                                            fn_mod,
                                                            Some(rty),
                                                            Some(&imp_subst),
                                                            &inf_t,
                                                            &inf_c,
                                                        )
                                                        .or_else(|| {
                                                            (unify_mod != fn_mod)
                                                                .then(|| {
                                                                    self.try_resolve_under(
                                                                        rte,
                                                                        unify_mod,
                                                                        Some(rty),
                                                                        Some(&imp_subst),
                                                                        &inf_t,
                                                                        &inf_c,
                                                                    )
                                                                })
                                                                .flatten()
                                                        })
                                                {
                                                    *slot = Some(rt);
                                                }
                                            }
                                        }
                                    }
                                    if let ExprKind::Call {
                                        callee,
                                        args: cargs,
                                    } = &call_expr.kind
                                        && let ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } = &callee.kind
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                    {
                                        if let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                        {
                                            let tpl =
                                                self.sema.generic_fns[gfid.0 as usize].clone();
                                            let tup_tes_opt =
                                                tpl.decl.ret.as_ref().and_then(|ret_te| {
                                                    if is_try {
                                                        if let TypeExprKind::Path {
                                                            segs: rsegs,
                                                            args: rargs,
                                                        } = &ret_te.kind
                                                            && matches!(
                                                                rsegs.last().map(String::as_str),
                                                                Some("Result" | "Option")
                                                            )
                                                            && (rargs.len() == 1
                                                                || rargs.len() == 2)
                                                            && let GenericArg::Type(ok_te) =
                                                                &rargs[0]
                                                            && let TypeExprKind::Tuple(tes) =
                                                                &ok_te.kind
                                                        {
                                                            Some(tes.as_slice())
                                                        } else {
                                                            None
                                                        }
                                                    } else if let TypeExprKind::Tuple(tes) =
                                                        &ret_te.kind
                                                    {
                                                        Some(tes.as_slice())
                                                    } else {
                                                        None
                                                    }
                                                });
                                            if let Some(tup_tes) = tup_tes_opt
                                                && tup_tes.len() == inferred_elems.len()
                                            {
                                                let mut inf_t = BTreeMap::new();
                                                let mut inf_c = BTreeMap::new();
                                                let typed_params: Vec<&TypeExpr> = tpl
                                                    .decl
                                                    .params
                                                    .iter()
                                                    .filter_map(|p| match p {
                                                        FnParam::Typed { ty, .. } => Some(ty),
                                                        _ => None,
                                                    })
                                                    .collect();
                                                for (ca, pte) in
                                                    cargs.iter().zip(typed_params.iter())
                                                {
                                                    if let Some(at) = self.quick_infer_expr_ty(ca) {
                                                        self.sema.unify_type_expr(
                                                            pte,
                                                            at,
                                                            &tpl.decl.generics,
                                                            &mut inf_t,
                                                            &mut inf_c,
                                                            tpl.mod_id,
                                                            None,
                                                        );
                                                    }
                                                }
                                                for (slot, rte) in
                                                    inferred_elems.iter().zip(tup_tes.iter())
                                                {
                                                    if let Some(st) = *slot {
                                                        self.sema.unify_type_expr(
                                                            rte,
                                                            st,
                                                            &tpl.decl.generics,
                                                            &mut inf_t,
                                                            &mut inf_c,
                                                            tpl.mod_id,
                                                            None,
                                                        );
                                                    }
                                                }
                                                for (slot, rte) in
                                                    inferred_elems.iter_mut().zip(tup_tes.iter())
                                                {
                                                    if slot.is_none()
                                                        && let Some(rt) = self.try_resolve_under(
                                                            rte, tpl.mod_id, None, None, &inf_t,
                                                            &inf_c,
                                                        )
                                                    {
                                                        *slot = Some(rt);
                                                    }
                                                }
                                            }
                                        } else if segs.len() >= 2
                                            && let Some(raw_gid) =
                                                self.sema.resolve_generic_type_path(
                                                    &segs[..segs.len() - 1],
                                                    self.mod_id,
                                                )
                                            && let gid = self.unwrap_generic_type_alias(raw_gid)
                                            && let Some((_, imp, fdecl, _)) =
                                                self.sema.find_generic_impl_for_type_template(
                                                    gid,
                                                    segs.last().unwrap(),
                                                )
                                        {
                                            let imp_mod = imp.mod_id;
                                            let mut all_gens = imp.block.generics.clone();
                                            all_gens.extend(fdecl.generics.iter().cloned());
                                            let imp_target = imp.block.target.clone();
                                            let replace_self = |te: &TypeExpr| -> TypeExpr {
                                                if matches!(
                                                    &te.kind,
                                                    TypeExprKind::Path { segs, args }
                                                        if segs.len() == 1
                                                            && args.is_empty()
                                                            && segs[0] == "Self"
                                                ) {
                                                    imp_target.clone()
                                                } else {
                                                    te.clone()
                                                }
                                            };
                                            let tup_tes_opt =
                                                fdecl.ret.as_ref().and_then(|ret_te| {
                                                    let (umod, exp_ret) = self
                                                        .expand_type_alias_for_unify(
                                                            imp_mod,
                                                            ret_te.clone(),
                                                        );
                                                    if is_try {
                                                        if let TypeExprKind::Path {
                                                            segs: rsegs,
                                                            args: rargs,
                                                        } = &exp_ret.kind
                                                            && matches!(
                                                                rsegs.last().map(String::as_str),
                                                                Some("Result" | "Option")
                                                            )
                                                            && (rargs.len() == 1
                                                                || rargs.len() == 2)
                                                            && let GenericArg::Type(ok_te) =
                                                                &rargs[0]
                                                            && let TypeExprKind::Tuple(tes) =
                                                                &ok_te.kind
                                                        {
                                                            Some((umod, tes.clone()))
                                                        } else {
                                                            None
                                                        }
                                                    } else if let TypeExprKind::Tuple(tes) =
                                                        &exp_ret.kind
                                                    {
                                                        Some((umod, tes.clone()))
                                                    } else {
                                                        None
                                                    }
                                                });
                                            if let Some((umod, tup_tes)) = tup_tes_opt
                                                && tup_tes.len() == inferred_elems.len()
                                            {
                                                let mut inf_t = BTreeMap::new();
                                                let mut inf_c = BTreeMap::new();
                                                let typed_params: Vec<&TypeExpr> = fdecl
                                                    .params
                                                    .iter()
                                                    .filter_map(|p| match p {
                                                        FnParam::Typed { ty, .. } => Some(ty),
                                                        _ => None,
                                                    })
                                                    .collect();
                                                for (ca, pte) in
                                                    cargs.iter().zip(typed_params.iter())
                                                {
                                                    if let Some(at) = self.quick_infer_expr_ty(ca) {
                                                        let eff_p = replace_self(pte);
                                                        self.sema.unify_type_expr(
                                                            &eff_p, at, &all_gens, &mut inf_t,
                                                            &mut inf_c, imp_mod, None,
                                                        );
                                                    }
                                                }
                                                for (slot, rte) in
                                                    inferred_elems.iter().zip(tup_tes.iter())
                                                {
                                                    if let Some(st) = *slot {
                                                        let eff_r = replace_self(rte);
                                                        self.sema.unify_type_expr(
                                                            &eff_r, st, &all_gens, &mut inf_t,
                                                            &mut inf_c, umod, None,
                                                        );
                                                    }
                                                }
                                                let self_resolved = self.try_resolve_under(
                                                    &imp_target,
                                                    imp_mod,
                                                    None,
                                                    None,
                                                    &inf_t,
                                                    &inf_c,
                                                );
                                                for (slot, rte) in
                                                    inferred_elems.iter_mut().zip(tup_tes.iter())
                                                {
                                                    if slot.is_none() {
                                                        let eff_r = replace_self(rte);
                                                        if let Some(rt) = self.try_resolve_under(
                                                            &eff_r,
                                                            umod,
                                                            self_resolved,
                                                            None,
                                                            &inf_t,
                                                            &inf_c,
                                                        ) {
                                                            *slot = Some(rt);
                                                        }
                                                    }
                                                }
                                            }
                                        } else if segs.len() >= 2
                                            && let Some(pty) = self.sema.resolve_type_path(
                                                &segs[..segs.len() - 1],
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some((_, imp_subst, fdecl, _, fn_mod, _)) = self
                                                .sema
                                                .find_generic_impl_method(pty, segs.last().unwrap())
                                                .or_else(|| {
                                                    self.sema.find_trait_impl_method(
                                                        pty,
                                                        segs.last().unwrap(),
                                                        None,
                                                    )
                                                })
                                        {
                                            let tup_tes_opt =
                                                fdecl.ret.as_ref().and_then(|ret_te| {
                                                    let (umod, exp_ret) = self
                                                        .expand_type_alias_for_unify(
                                                            fn_mod,
                                                            ret_te.clone(),
                                                        );
                                                    if is_try {
                                                        if let TypeExprKind::Path {
                                                            segs: rsegs,
                                                            args: rargs,
                                                        } = &exp_ret.kind
                                                            && matches!(
                                                                rsegs.last().map(String::as_str),
                                                                Some("Result" | "Option")
                                                            )
                                                            && (rargs.len() == 1
                                                                || rargs.len() == 2)
                                                            && let GenericArg::Type(ok_te) =
                                                                &rargs[0]
                                                            && let TypeExprKind::Tuple(tes) =
                                                                &ok_te.kind
                                                        {
                                                            Some((umod, tes.clone()))
                                                        } else {
                                                            None
                                                        }
                                                    } else if let TypeExprKind::Tuple(tes) =
                                                        &exp_ret.kind
                                                    {
                                                        Some((umod, tes.clone()))
                                                    } else {
                                                        None
                                                    }
                                                });
                                            if let Some((umod, tup_tes)) = tup_tes_opt
                                                && tup_tes.len() == inferred_elems.len()
                                            {
                                                let mut inf_t = BTreeMap::new();
                                                let mut inf_c = BTreeMap::new();
                                                for (slot, rte) in
                                                    inferred_elems.iter().zip(tup_tes.iter())
                                                {
                                                    if let Some(st) = *slot {
                                                        self.sema.unify_type_expr(
                                                            rte,
                                                            st,
                                                            &fdecl.generics,
                                                            &mut inf_t,
                                                            &mut inf_c,
                                                            umod,
                                                            Some(pty),
                                                        );
                                                    }
                                                }
                                                for (slot, rte) in
                                                    inferred_elems.iter_mut().zip(tup_tes.iter())
                                                {
                                                    if slot.is_none()
                                                        && let Some(rt) = self.try_resolve_under(
                                                            rte,
                                                            umod,
                                                            Some(pty),
                                                            Some(&imp_subst),
                                                            &inf_t,
                                                            &inf_c,
                                                        )
                                                    {
                                                        *slot = Some(rt);
                                                    }
                                                }
                                            }
                                        }
                                    } else if let ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } = &call_expr.kind
                                    {
                                        let (eff_recv, eff_method, is_then_unzip) = if method
                                            == "unzip"
                                            && args.is_empty()
                                            && let ExprKind::MethodCall {
                                                method: tm,
                                                args: ta,
                                                ..
                                            } = &receiver.kind
                                            && tm == "then"
                                            && ta.len() == 1
                                            && let ExprKind::Closure {
                                                params: cparams,
                                                body: cbody,
                                                ..
                                            } = &ta[0].kind
                                            && cparams.is_empty()
                                        {
                                            let mut cb = cbody.as_ref();
                                            while let ExprKind::Block { block: b, .. } = &cb.kind {
                                                if b.stmts.is_empty()
                                                    && let Some(t) = b.tail.as_deref()
                                                {
                                                    cb = t;
                                                } else {
                                                    break;
                                                }
                                            }
                                            if let ExprKind::MethodCall {
                                                receiver: ir,
                                                method: im,
                                                ..
                                            } = &cb.kind
                                            {
                                                (ir.as_ref(), im.as_str(), true)
                                            } else {
                                                (receiver.as_ref(), method.as_str(), false)
                                            }
                                        } else {
                                            (receiver.as_ref(), method.as_str(), false)
                                        };
                                        if let Some(raw_rty) = self.quick_infer_expr_ty(eff_recv) {
                                            let mut recv_cands = Vec::with_capacity(4);
                                            let mut cur = raw_rty;
                                            for _ in 0..3 {
                                                recv_cands.push(cur);
                                                if let TypeKind::Array { elem, .. } =
                                                    *self.sema.types.get(cur)
                                                {
                                                    recv_cands
                                                        .push(self.sema.types.intern_slice(elem));
                                                }
                                                if let Some(inner) =
                                                    self.sema.types.deref_inner(cur)
                                                {
                                                    cur = inner;
                                                } else {
                                                    break;
                                                }
                                            }
                                            let found_m = recv_cands.into_iter().find_map(|cand| {
                                                self.sema
                                                    .find_generic_impl_method(cand, eff_method)
                                                    .or_else(|| {
                                                        self.sema.find_trait_impl_method(
                                                            cand, eff_method, None,
                                                        )
                                                    })
                                                    .map(|m| (cand, m))
                                            });
                                            let ogid_opt = is_then_unzip
                                                .then(|| self.sema.core_option_gid())
                                                .flatten();
                                            if let Some((pty, (_, imp_subst, fdecl, _, fn_mod, _))) =
                                                found_m
                                                && let Some((umod, tup_tes)) =
                                                    fdecl.ret.as_ref().and_then(|ret_te| {
                                                        let (umod, exp_ret) = self
                                                            .expand_type_alias_for_unify(
                                                                fn_mod,
                                                                ret_te.clone(),
                                                            );
                                                        if is_try {
                                                            if let TypeExprKind::Path {
                                                                segs: rsegs,
                                                                args: rargs,
                                                            } = &exp_ret.kind
                                                                && matches!(
                                                                    rsegs
                                                                        .last()
                                                                        .map(String::as_str),
                                                                    Some("Result" | "Option")
                                                                )
                                                                && (rargs.len() == 1
                                                                    || rargs.len() == 2)
                                                                && let GenericArg::Type(ok_te) =
                                                                    &rargs[0]
                                                                && let TypeExprKind::Tuple(tes) =
                                                                    &ok_te.kind
                                                            {
                                                                Some((umod, tes.clone()))
                                                            } else {
                                                                None
                                                            }
                                                        } else if let TypeExprKind::Tuple(tes) =
                                                            &exp_ret.kind
                                                        {
                                                            Some((umod, tes.clone()))
                                                        } else {
                                                            None
                                                        }
                                                    })
                                                && tup_tes.len() == inferred_elems.len()
                                            {
                                                let mut inf_t = BTreeMap::new();
                                                let mut inf_c = BTreeMap::new();
                                                for (slot, rte) in
                                                    inferred_elems.iter().zip(tup_tes.iter())
                                                {
                                                    if let Some(st) = *slot {
                                                        let eff_st = if let Some(ogid) = ogid_opt {
                                                            self.sema
                                                                .mono_type_origin
                                                                .get(&st)
                                                                .and_then(|(g, ma)| {
                                                                    (*g == ogid).then(|| {
                                                                        match ma.first() {
                                                                            Some(
                                                                                MonoArg::Type(t),
                                                                            ) => Some(*t),
                                                                            _ => None,
                                                                        }
                                                                    })
                                                                })
                                                                .flatten()
                                                                .unwrap_or(st)
                                                        } else {
                                                            st
                                                        };
                                                        self.sema.unify_type_expr(
                                                            rte,
                                                            eff_st,
                                                            &fdecl.generics,
                                                            &mut inf_t,
                                                            &mut inf_c,
                                                            umod,
                                                            Some(pty),
                                                        );
                                                    }
                                                }
                                                for (slot, rte) in
                                                    inferred_elems.iter_mut().zip(tup_tes.iter())
                                                {
                                                    if slot.is_none()
                                                        && let Some(rt) = self.try_resolve_under(
                                                            rte,
                                                            umod,
                                                            Some(pty),
                                                            Some(&imp_subst),
                                                            &inf_t,
                                                            &inf_c,
                                                        )
                                                    {
                                                        let wrapped = if let Some(ogid) = ogid_opt {
                                                            self.sema
                                                                .instantiate_generic_type_mono(
                                                                    ogid,
                                                                    vec![MonoArg::Type(rt)],
                                                                    ie.span,
                                                                )
                                                                .ok()
                                                        } else {
                                                            Some(rt)
                                                        };
                                                        if let Some(w) = wrapped {
                                                            *slot = Some(w);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if let ExprKind::Match { scrutinee, arms } = &ie.kind
                                    && (inferred_elems.iter().any(Option::is_some)
                                        || arms.iter().any(|arm| {
                                            matches!(
                                                &arm.body.kind,
                                                ExprKind::Block { block: b, .. }
                                                    if b.tail.as_deref().is_some_and(|t| {
                                                        matches!(&t.kind, ExprKind::Tuple(es) if es.len() == elems.len())
                                                    })
                                                    && b.stmts.iter().any(|st| {
                                                        matches!(
                                                            &st.kind,
                                                            StmtKind::Let { init: Some(linit), .. }
                                                                if expr_needs_inference_hint(linit)
                                                                    || self.expr_has_unbound_generic_ret(linit)
                                                        )
                                                    })
                                            )
                                        }))
                                {
                                    fn collect_match_tuples<'b>(
                                        e: &'b Expr,
                                        out: &mut Vec<(Option<&'b Block>, &'b [Expr])>,
                                        depth: usize,
                                    ) {
                                        if depth >= 6 {
                                            return;
                                        }
                                        match &e.kind {
                                            ExprKind::Tuple(es) => out.push((None, es.as_slice())),
                                            ExprKind::Block { block, .. } => {
                                                if let Some(t) = block.tail.as_deref() {
                                                    if let ExprKind::Tuple(es) = &t.kind {
                                                        out.push((Some(block), es.as_slice()));
                                                    } else {
                                                        collect_match_tuples(t, out, depth + 1);
                                                    }
                                                }
                                            }
                                            ExprKind::Match { .. } => {}
                                            ExprKind::If {
                                                then_blk,
                                                else_expr,
                                                ..
                                            } => {
                                                if let Some(t) = then_blk.tail.as_deref() {
                                                    if let ExprKind::Tuple(es) = &t.kind {
                                                        out.push((Some(then_blk), es.as_slice()));
                                                    } else {
                                                        collect_match_tuples(t, out, depth + 1);
                                                    }
                                                }
                                                if let Some(ee) = else_expr {
                                                    collect_match_tuples(ee, out, depth + 1);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    let scrut_ty = self.quick_infer_expr_ty(scrutinee);
                                    let mut filled = inferred_elems.clone();
                                    let mut slot_ok: Vec<Option<TypeId>> = vec![None; filled.len()];
                                    let mut slot_err: Vec<Option<TypeId>> =
                                        vec![None; filled.len()];
                                    let mut slot_some: Vec<Option<TypeId>> =
                                        vec![None; filled.len()];
                                    for arm in arms {
                                        let mut tups = Vec::new();
                                        collect_match_tuples(&arm.body, &mut tups, 0);
                                        if tups.is_empty() {
                                            continue;
                                        }
                                        let mark = self.hint_env.len();
                                        if let Some(sty) = scrut_ty {
                                            self.push_pat_hint_bindings(&arm.pat, sty, "");
                                        }
                                        for (blk_opt, es) in tups {
                                            if es.len() != filled.len() {
                                                continue;
                                            }
                                            let bmark = self.hint_env.len();
                                            if let Some(blk) = blk_opt {
                                                for st in &blk.stmts {
                                                    if let StmtKind::Let { pat, ty, init, .. } =
                                                        &st.kind
                                                    {
                                                        let bt = ty
                                                            .as_ref()
                                                            .filter(|te| !type_expr_has_infer(te))
                                                            .and_then(|te| {
                                                                self.sema
                                                                    .resolve_type(
                                                                        te,
                                                                        self.mod_id,
                                                                        self.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .or_else(|| {
                                                                init.as_ref().and_then(|ie| {
                                                                    self.quick_infer_expr_ty(ie)
                                                                })
                                                            });
                                                        if let Some(bt) = bt {
                                                            self.push_pat_hint_bindings(
                                                                pat, bt, "",
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                            for (j, ej) in es.iter().enumerate() {
                                                let is_typed_vec_block = matches!(
                                                    &ej.kind,
                                                    ExprKind::Block { block: vb, .. }
                                                        if vb.tail.as_deref().is_some_and(|t| {
                                                            is_var_path(t, "__v")
                                                                || is_var_path(t, "__vec_lit")
                                                                || is_var_path(t, "__vec_buf")
                                                        })
                                                ) && !ast_util::expr_has_untyped_num_lit(ej);
                                                if !is_untyped_int_expr(ej)
                                                    && !is_untyped_float_expr(ej)
                                                    && (!expr_needs_inference_hint(ej)
                                                        || is_typed_vec_block)
                                                    && let Some(et) = self.quick_infer_expr_ty(ej)
                                                    && !self.sema.types.is_unsized(et)
                                                {
                                                    let keep_existing = match filled[j] {
                                                        Some(cur) if cur != et => {
                                                            (self.sema.types.is_int(cur)
                                                                && cur != TY_I32
                                                                && et == TY_I32)
                                                                || (self
                                                                    .sema
                                                                    .vec_elem_ty(cur)
                                                                    .is_some_and(|e| {
                                                                        e != TY_I32
                                                                            && self
                                                                                .sema
                                                                                .types
                                                                                .is_int(e)
                                                                    })
                                                                    && self.sema.vec_elem_ty(et)
                                                                        == Some(TY_I32))
                                                        }
                                                        _ => false,
                                                    };
                                                    if !keep_existing {
                                                        filled[j] = Some(et);
                                                    }
                                                } else if filled[j].is_none()
                                                    && let Some(blk) = blk_opt
                                                    && let PatKind::Ident {
                                                        name: out_nm,
                                                        subpat: None,
                                                        ..
                                                    } = &elems[j].kind
                                                    && let Some(local_init) =
                                                        blk.stmts.iter().rev().find_map(|st| {
                                                            if let StmtKind::Let {
                                                                pat:
                                                                    Pat {
                                                                        kind:
                                                                            PatKind::Ident {
                                                                                name: lnm,
                                                                                subpat: None,
                                                                                ..
                                                                            },
                                                                        ..
                                                                    },
                                                                init: Some(linit),
                                                                ..
                                                            } = &st.kind
                                                                && is_var_path(ej, lnm)
                                                            {
                                                                Some(linit)
                                                            } else {
                                                                None
                                                            }
                                                        })
                                                    && let Some(cty) = self
                                                        .infer_collection_ctor_hint(
                                                            out_nm,
                                                            local_init,
                                                            rem,
                                                            block.tail.as_deref(),
                                                            None,
                                                            false,
                                                        )
                                                    && !self.sema.types.is_unsized(cty)
                                                {
                                                    filled[j] = Some(cty);
                                                } else if filled[j].is_none()
                                                    && let ExprKind::Call { callee, args } =
                                                        &ej.kind
                                                    && args.len() == 1
                                                    && let ExprKind::Path {
                                                        segs,
                                                        parent_ty_args,
                                                        ty_args,
                                                    } = &callee.kind
                                                    && parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && let Some(it) =
                                                        self.quick_infer_expr_ty(&args[0])
                                                    && !self.sema.types.is_unsized(it)
                                                {
                                                    match segs.last().map(String::as_str) {
                                                        Some("Ok") if slot_ok[j].is_none() => {
                                                            slot_ok[j] = Some(it);
                                                        }
                                                        Some("Err") if slot_err[j].is_none() => {
                                                            slot_err[j] = Some(it);
                                                        }
                                                        Some("Some") if slot_some[j].is_none() => {
                                                            slot_some[j] = Some(it);
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                            self.hint_env.truncate(bmark);
                                        }
                                        self.hint_env.truncate(mark);
                                    }
                                    for j in 0..filled.len() {
                                        if let (Some(ot), Some(et)) = (slot_ok[j], slot_err[j])
                                            && let Some(rgid) = self.sema.core_result_gid()
                                            && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                                rgid,
                                                vec![MonoArg::Type(ot), MonoArg::Type(et)],
                                                ie.span,
                                            )
                                        {
                                            filled[j] = Some(rt);
                                        } else if let Some(st) = slot_some[j]
                                            && let Some(ogid) = self.sema.core_option_gid()
                                            && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                                ogid,
                                                vec![MonoArg::Type(st)],
                                                ie.span,
                                            )
                                        {
                                            filled[j] = Some(ot);
                                        }
                                    }
                                    if filled.iter().all(Option::is_some) {
                                        let concrete: Vec<TypeId> =
                                            filled.into_iter().flatten().collect();
                                        hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                    }
                                } else if inferred_elems
                                    .iter()
                                    .all(|s| s.is_some_and(|t| t != TY_I32))
                                {
                                    let concrete: Vec<TypeId> =
                                        inferred_elems.into_iter().flatten().collect();
                                    hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                } else if let ExprKind::If {
                                    then_blk,
                                    else_expr: Some(ee),
                                    ..
                                }
                                | ExprKind::IfLet {
                                    then_blk,
                                    else_expr: Some(ee),
                                    ..
                                } = &ie.kind
                                    && inferred_elems.iter().any(Option::is_some)
                                    && let Some(if_ty) = self
                                        .infer_if_branches_expected_with_seed(
                                            then_blk,
                                            ee,
                                            &inferred_elems,
                                            ie.span,
                                        )
                                        .or_else(|| {
                                            // `if c { let (a, b) = ctx.new_var(); (Some(a), Some(b)) } else { (None, None) }`
                                            // where one slot of `inferred_elems` is already known as `Option<WriteVar<T>>`.
                                            let tail_es = match then_blk.tail.as_deref().map(|e| &e.kind) {
                                                Some(ExprKind::Tuple(es)) if es.len() == inferred_elems.len() => es,
                                                _ => return None,
                                            };
                                            let ogid = self.sema.core_option_gid()?;
                                            let mut inner_names: Vec<(bool, String)> = Vec::with_capacity(tail_es.len());
                                            for te in tail_es {
                                                if let ExprKind::Call { callee, args } = &te.kind
                                                    && args.len() == 1
                                                    && let ExprKind::Path { segs, parent_ty_args, ty_args } = &callee.kind
                                                    && parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && segs.last().map(String::as_str) == Some("Some")
                                                    && let ExprKind::Path { segs: aseg, parent_ty_args: apa, ty_args: ata } = &args[0].kind
                                                    && aseg.len() == 1 && apa.is_empty() && ata.is_empty()
                                                {
                                                    inner_names.push((true, aseg[0].clone()));
                                                } else if let ExprKind::Path { segs, parent_ty_args, ty_args } = &te.kind
                                                    && segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty()
                                                {
                                                    inner_names.push((false, segs[0].clone()));
                                                } else {
                                                    return None;
                                                }
                                            }
                                            let mut found_call = None;
                                            for st in then_blk.stmts.iter().rev() {
                                                if let StmtKind::Let {
                                                    pat: Pat { kind: PatKind::Tuple { elems: pelems, rest_pos: None }, .. },
                                                    init: Some(linit),
                                                    ..
                                                } = &st.kind
                                                    && pelems.len() == inner_names.len()
                                                    && pelems.iter().zip(inner_names.iter()).all(|(p, (_, nm))| {
                                                        matches!(&p.kind, PatKind::Ident { name, subpat: None, .. } if name == nm)
                                                    })
                                                {
                                                    found_call = Some(linit);
                                                    break;
                                                }
                                            }
                                            let linit = found_call?;
                                            let (tpl_mod, tpl_self, imp_subst, fgens, ret_te) = match &linit.kind {
                                                ExprKind::MethodCall { receiver, method, ty_args, args } if ty_args.is_empty() => {
                                                    let rty_raw = self.quick_infer_expr_ty(receiver)?;
                                                    let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
                                                    let (_, imp_subst, fdecl, _, fn_mod, _) =
                                                        self.sema.find_generic_impl_method(rty, method)?;
                                                    if fdecl.generics.is_empty() || fdecl.params.len() != args.len() + 1 {
                                                        return None;
                                                    }
                                                    (fn_mod, Some(rty), Some(imp_subst), fdecl.generics.clone(), fdecl.ret.clone()?)
                                                }
                                                _ => return None,
                                            };
                                            let TypeExprKind::Tuple(ref ret_elems) = ret_te.kind else {
                                                return None;
                                            };
                                            if ret_elems.len() != inferred_elems.len() {
                                                return None;
                                            }
                                            let mut inf_t = BTreeMap::new();
                                            let mut inf_c = BTreeMap::new();
                                            for ((is_some, _), (ret_el, seed)) in inner_names.iter().zip(ret_elems.iter().zip(inferred_elems.iter())) {
                                                let Some(st) = *seed else { continue };
                                                let unwrapped = if *is_some {
                                                    let (g, ma) = self.sema.mono_type_origin.get(&st)?;
                                                    if *g != ogid { return None; }
                                                    match ma.first()? {
                                                        MonoArg::Type(t) => *t,
                                                        _ => return None,
                                                    }
                                                } else {
                                                    st
                                                };
                                                self.sema.unify_type_expr(
                                                    ret_el,
                                                    unwrapped,
                                                    &fgens,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    tpl_mod,
                                                    tpl_self,
                                                );
                                            }
                                            if inf_t.is_empty() && inf_c.is_empty() {
                                                return None;
                                            }
                                            let mut out_elems = Vec::with_capacity(ret_elems.len());
                                            for ((is_some, _), ret_el) in inner_names.iter().zip(ret_elems.iter()) {
                                                let rt = self.try_resolve_under(
                                                    ret_el,
                                                    tpl_mod,
                                                    tpl_self,
                                                    imp_subst.as_ref(),
                                                    &inf_t,
                                                    &inf_c,
                                                )?;
                                                let final_t = if *is_some {
                                                    self.sema.instantiate_generic_type_mono(
                                                        ogid,
                                                        vec![MonoArg::Type(rt)],
                                                        ie.span,
                                                    ).ok()?
                                                } else {
                                                    rt
                                                };
                                                out_elems.push(final_t);
                                            }
                                            Some(self.sema.types.intern_tuple(out_elems))
                                        })
                                {
                                    hint_ty = Some(if_ty);
                                } else if inferred_elems.iter().all(Option::is_some) {
                                    let concrete: Vec<TypeId> =
                                        inferred_elems.into_iter().flatten().collect();
                                    hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                } else if elems.len() == 2
                                    && matches!(
                                        &ie.kind,
                                        ExprKind::MethodCall { method, ty_args, .. }
                                            if method == "partition" && ty_args.is_empty()
                                    )
                                    && let Some(b_ty) = inferred_elems[0].or(inferred_elems[1])
                                {
                                    hint_ty = Some(self.sema.types.intern_tuple(vec![b_ty, b_ty]));
                                } else if elems.len() == 2
                                    && let Some(r0) = inferred_elems[0]
                                    && inferred_elems[1].is_none()
                                    && let Some((rgid, rmargs)) =
                                        self.sema.mono_type_origin.get(&r0).cloned()
                                    && self.sema.generic_types[rgid.0 as usize].name == "Ref"
                                    && let Some(&MonoArg::Type(b_ty)) = rmargs.first()
                                {
                                    hint_ty = Some(self.sema.types.intern_tuple(vec![r0, b_ty]));
                                } else if inferred_elems.iter().any(Option::is_some)
                                    && let ExprKind::Call { callee, .. } = &ie.kind
                                    && let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &callee.kind
                                    && parent_ty_args.is_empty()
                                    && ty_args.is_empty()
                                    && let Some(gfid) =
                                        self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                {
                                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                                    if let Some(TypeExpr {
                                        kind: TypeExprKind::Tuple(ret_tes),
                                        ..
                                    }) = &tpl.decl.ret
                                        && ret_tes.len() == inferred_elems.len()
                                    {
                                        let mut inf_types = BTreeMap::new();
                                        let mut inf_consts = BTreeMap::new();
                                        for (rte, opt_t) in
                                            ret_tes.iter().zip(inferred_elems.iter())
                                        {
                                            if let Some(t) = *opt_t {
                                                self.sema.unify_type_expr(
                                                    rte,
                                                    t,
                                                    &tpl.decl.generics,
                                                    &mut inf_types,
                                                    &mut inf_consts,
                                                    tpl.mod_id,
                                                    None,
                                                );
                                            }
                                        }
                                        let mut concrete = Vec::with_capacity(ret_tes.len());
                                        let mut ok = true;
                                        for (rte, opt_t) in
                                            ret_tes.iter().zip(inferred_elems.iter())
                                        {
                                            if let Some(t) = *opt_t {
                                                concrete.push(t);
                                            } else if let Some(rt) = self.try_resolve_under(
                                                rte,
                                                tpl.mod_id,
                                                None,
                                                None,
                                                &inf_types,
                                                &inf_consts,
                                            ) {
                                                concrete.push(rt);
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                        if ok {
                                            hint_ty = Some(self.sema.types.intern_tuple(concrete));
                                        }
                                    }
                                } else if let Some(es) = tuple_exprs
                                    && inferred_elems.iter().any(Option::is_some)
                                {
                                    let mut checked_es = Vec::with_capacity(es.len());
                                    let mut tys = Vec::with_capacity(es.len());
                                    let mut ok = true;
                                    for (e, eh) in es.iter().zip(inferred_elems.iter()) {
                                        if let Ok(he) = self.check_expr(e, *eh) {
                                            tys.push(he.ty);
                                            checked_es.push(he);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    if ok {
                                        let _ = checked_es;
                                        hint_ty = Some(self.sema.types.intern_tuple(tys));
                                    }
                                }
                            }
                        } else if ann_ty.is_none()
                            && let PatKind::Slice {
                                prefix,
                                rest: None,
                                suffix,
                            } = &pat.kind
                            && let Some(ie) = init
                            && (self.expr_has_unbound_generic_ret(ie)
                                || expr_needs_inference_hint(ie))
                        {
                            let n = (prefix.len() + suffix.len()) as u64;
                            let rem = &block.stmts[stmt_idx + 1..];
                            let elem_ty = prefix
                                .iter()
                                .chain(suffix.iter())
                                .find_map(|p| {
                                    if let PatKind::Ident {
                                        name, subpat: None, ..
                                    } = &p.kind
                                    {
                                        self.infer_local_hint(
                                            name,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        )
                                        .filter(|&t| !self.sema.types.is_unsized(t))
                                        .or_else(|| {
                                            for (j, rst) in rem.iter().enumerate() {
                                                if let StmtKind::Let {
                                                    pat:
                                                        Pat {
                                                            kind:
                                                                PatKind::Ident {
                                                                    name: arr_name,
                                                                    subpat: None,
                                                                    ..
                                                                },
                                                            ..
                                                        },
                                                    ty: None,
                                                    init:
                                                        Some(Expr {
                                                            kind: ExprKind::Array(es),
                                                            ..
                                                        }),
                                                    ..
                                                } = &rst.kind
                                                    && es.iter().any(|e| is_var_path(e, name))
                                                    && let Some(arr_ty) = self.infer_local_hint(
                                                        arr_name,
                                                        &rem[j + 1..],
                                                        block.tail.as_deref(),
                                                        expected,
                                                    )
                                                    && let TypeKind::Array { elem, .. } =
                                                        *self.sema.types.get(arr_ty)
                                                {
                                                    return Some(elem);
                                                }
                                            }
                                            None
                                        })
                                    } else {
                                        None
                                    }
                                })
                                .or_else(|| {
                                    // Unwrap `foo(args).ok_or(...)?` -> `Option<[T; N]>` -> `T`.
                                    let mut cur = ie;
                                    loop {
                                        match &cur.kind {
                                            ExprKind::Try(inner) => cur = inner,
                                            ExprKind::MethodCall {
                                                receiver, method, ..
                                            } if matches!(
                                                method.as_str(),
                                                "ok_or" | "ok_or_else" | "unwrap" | "expect"
                                            ) =>
                                            {
                                                cur = receiver
                                            }
                                            _ => break,
                                        }
                                    }
                                    if let ExprKind::Call { callee, .. } = &cur.kind
                                        && let ExprKind::Path { segs, .. } = &callee.kind
                                        && let Some(gfid) =
                                            self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                    {
                                        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                                        if let Some(ret_te) = &tpl.decl.ret {
                                            let arr_te = match &ret_te.kind {
                                                TypeExprKind::Array(elem, _) => Some(elem.as_ref()),
                                                TypeExprKind::Path { args, .. } => {
                                                    args.first().and_then(|ga| match ga {
                                                        GenericArg::Type(TypeExpr {
                                                            kind: TypeExprKind::Array(elem, _),
                                                            ..
                                                        }) => Some(elem.as_ref()),
                                                        _ => None,
                                                    })
                                                }
                                                _ => None,
                                            };
                                            if let Some(ete) = arr_te {
                                                return self
                                                    .sema
                                                    .resolve_type(ete, tpl.mod_id, None)
                                                    .ok();
                                            }
                                        }
                                    }
                                    None
                                });
                            if let Some(et) = elem_ty {
                                hint_ty = Some(self.sema.types.intern_array(et, n));
                            } else {
                                // Handle `let [a, ...] = slice.try_into().unwrap();` on `&[T]`/`&mut [T]`.
                                let mut cur = ie;
                                loop {
                                    match &cur.kind {
                                        ExprKind::Try(inner) => cur = inner,
                                        ExprKind::MethodCall {
                                            receiver, method, ..
                                        } if matches!(
                                            method.as_str(),
                                            "ok_or" | "ok_or_else" | "unwrap" | "expect"
                                        ) =>
                                        {
                                            cur = receiver
                                        }
                                        _ => break,
                                    }
                                }
                                if let ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    ty_args,
                                    args,
                                } = &cur.kind
                                    && method == "try_into"
                                    && ty_args.is_empty()
                                    && args.is_empty()
                                    && let Some(rty) = self.quick_infer_expr_ty(receiver)
                                    && let TypeKind::Ref { mutable, inner } =
                                        *self.sema.types.get(rty)
                                    && let TypeKind::Slice(elem) = *self.sema.types.get(inner)
                                {
                                    let arr_ty = self.sema.types.intern_array(elem, n);
                                    let is_copy =
                                        self.sema.core_trait_id("marker", "Copy").is_some_and(
                                            |ctid| self.sema.type_implements_trait(elem, ctid),
                                        );
                                    hint_ty = Some(if !is_copy {
                                        self.sema.types.intern_ref(mutable, arr_ty)
                                    } else {
                                        arr_ty
                                    });
                                }
                            }
                        }
                        let prev_csig = self.expected_closure_sig.clone();
                        self.expected_closure_sig = closure_sig_hint;
                        let mut set_prov_try = false;
                        let prev_prov_try = self.provisional_try_ret;
                        let prev_prov_ok = self.provisional_result_ok;
                        let prev_prov_err = self.provisional_result_err;
                        let prev_arg_rfo_let = self.arg_future_output;
                        let prev_layer_sub = self.layer_subscriber_hint;
                        let prev_try_err_let = self.try_err_hint;
                        if init
                            .as_ref()
                            .is_some_and(|ie| matches!(ie.kind, ExprKind::Closure { .. }))
                            && (self.provisional_result_ok.is_some()
                                || self.provisional_result_err.is_some())
                        {
                            self.provisional_result_ok = None;
                            self.provisional_result_err = None;
                            set_prov_try = true;
                        }
                        if ann_ty.is_none()
                            && hint_ty.is_none()
                            && let PatKind::TupleStruct {
                                path: tsp,
                                elems: tse,
                                ..
                            } = &pat.kind
                            && tse.len() == 1
                            && let PatKind::Ident {
                                name: inner_name,
                                subpat: None,
                                ..
                            } = &tse[0].kind
                            && let Some(ie) = init
                            && (self.expr_has_unbound_generic_ret(ie)
                                || expr_needs_inference_hint(ie))
                        {
                            let rem = &block.stmts[stmt_idx + 1..];
                            let vname = tsp.last().map(String::as_str);
                            if let Some(inner_ty) = self.infer_local_hint(
                                inner_name,
                                rem,
                                block.tail.as_deref(),
                                expected,
                            ) && !self.sema.types.is_unsized(inner_ty)
                            {
                                if vname == Some("Some")
                                    && let Some(opt_gid) = self.sema.core_option_gid()
                                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                        opt_gid,
                                        vec![MonoArg::Type(inner_ty)],
                                        st.span,
                                    )
                                {
                                    hint_ty = Some(ot);
                                } else if vname == Some("Ok")
                                    && matches!(
                                        &ie.kind,
                                        ExprKind::MethodCall { method, .. }
                                            if matches!(method.as_str(), "try_into" | "parse")
                                    )
                                    && let Some(res_gid) = self.sema.core_result_gid()
                                {
                                    let err_ty = self
                                        .sema
                                        .resolve_type_path(
                                            &[
                                                String::new(),
                                                String::from("core"),
                                                String::from("array"),
                                                String::from("TryFromSliceError"),
                                            ],
                                            self.mod_id,
                                            None,
                                        )
                                        .unwrap_or(TY_UNIT);
                                    if let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                        res_gid,
                                        vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                                        st.span,
                                    ) {
                                        hint_ty = Some(rt);
                                    }
                                }
                            }
                        }
                        if ann_ty.is_none()
                            && hint_ty.is_none()
                            && let PatKind::TupleStruct {
                                path: tsp,
                                elems: tse,
                                ..
                            } = &pat.kind
                            && tse.len() == 1
                            && matches!(tsp.last().map(String::as_str), Some("Ok" | "Some"))
                            && let PatKind::Slice {
                                prefix,
                                rest: None,
                                suffix,
                            } = &tse[0].kind
                            && let Some(ie) = init.as_ref()
                            && let ExprKind::Call {
                                callee,
                                args: cargs,
                            } = &ie.kind
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                        {
                            let arr_len = (prefix.len() + suffix.len()) as i128;
                            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                            if let Some(ret_te) = &tpl.decl.ret
                                && let TypeExprKind::Path { args: rargs, .. } = &ret_te.kind
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Array(_, len_e),
                                    ..
                                })) = rargs.first()
                                && let ExprKind::Path {
                                    segs: lsegs,
                                    parent_ty_args: lpta,
                                    ty_args: lta,
                                } = &len_e.kind
                                && lsegs.len() == 1
                                && lpta.is_empty()
                                && lta.is_empty()
                                && tpl.decl.generics.iter().any(|gp| {
                                    matches!(
                                        gp,
                                        GenericParam::Const { name, .. } if name == &lsegs[0]
                                    )
                                })
                            {
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                inf_c.insert(lsegs[0].clone(), (arr_len, TY_USIZE));
                                let ptes: Vec<&TypeExpr> = tpl
                                    .decl
                                    .params
                                    .iter()
                                    .filter_map(|p| match p {
                                        FnParam::Typed { ty, .. } => Some(ty),
                                        _ => None,
                                    })
                                    .collect();
                                for (a, pte) in cargs.iter().zip(ptes.iter()) {
                                    if let Some(at) = self.quick_infer_expr_ty(a) {
                                        self.sema.unify_type_expr(
                                            pte,
                                            at,
                                            &tpl.decl.generics,
                                            &mut inf_t,
                                            &mut inf_c,
                                            tpl.mod_id,
                                            None,
                                        );
                                    }
                                }
                                if let Some(rt) = self.try_resolve_under(
                                    ret_te, tpl.mod_id, None, None, &inf_t, &inf_c,
                                ) {
                                    hint_ty = Some(rt);
                                }
                            }
                        }
                        if ann_ty.is_none()
                            && hint_ty.is_none()
                            && let PatKind::Tuple {
                                elems: pelems,
                                rest_pos: None,
                            } = &pat.kind
                            && !pelems.is_empty()
                            && let Some(ie) = init.as_ref()
                            && let ExprKind::Call { callee, args } = &ie.kind
                            && let ExprKind::Path {
                                segs,
                                parent_ty_args,
                                ty_args,
                            } = &callee.kind
                            && segs.len() >= 2
                            && parent_ty_args.is_empty()
                            && ty_args.is_empty()
                            && let Some(raw_gid) = self
                                .sema
                                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        {
                            let gid = self.sema.unwrap_generic_type_alias(raw_gid);
                            if let Some((_, imp, fdecl, _)) = self
                                .sema
                                .find_generic_impl_for_type_template(gid, segs.last().unwrap())
                                && let Some(ret_te) = &fdecl.ret
                                && let TypeExprKind::Tuple(ret_tup) = &ret_te.kind
                                && ret_tup.len() == pelems.len()
                            {
                                let rem = &block.stmts[stmt_idx + 1..];
                                let mut all_gens = imp.block.generics.clone();
                                all_gens.extend(fdecl.generics.iter().cloned());
                                let mut inf_t = BTreeMap::new();
                                let mut inf_c = BTreeMap::new();
                                for (p, a) in fdecl.params.iter().zip(args.iter()) {
                                    if let FnParam::Typed { ty: pte, .. } = p
                                        && let Some(aty) = self.quick_infer_expr_ty(a)
                                    {
                                        self.sema.unify_type_expr(
                                            pte, aty, &all_gens, &mut inf_t, &mut inf_c,
                                            imp.mod_id, None,
                                        );
                                    }
                                }
                                for (pe, rte) in pelems.iter().zip(ret_tup.iter()) {
                                    if let PatKind::Ident {
                                        name, subpat: None, ..
                                    } = &pe.kind
                                    {
                                        let is_self_te = matches!(
                                            &rte.kind,
                                            TypeExprKind::Path { segs: rsegs, args: rargs }
                                                if rsegs.len() == 1
                                                    && rsegs[0] == "Self"
                                                    && rargs.is_empty()
                                        );
                                        let elem_gid = if is_self_te {
                                            Some(gid)
                                        } else if let TypeExprKind::Path { segs: rsegs, .. } =
                                            &rte.kind
                                        {
                                            self.sema
                                                .resolve_generic_type_path(rsegs, imp.mod_id)
                                                .map(|g| self.sema.unwrap_generic_type_alias(g))
                                        } else {
                                            None
                                        };
                                        let prev_tgid = self.hint_target_gid;
                                        if let Some(eg) = elem_gid {
                                            self.hint_target_gid = Some(eg);
                                        }
                                        let h_opt = self.infer_local_hint(
                                            name,
                                            rem,
                                            block.tail.as_deref(),
                                            expected,
                                        );
                                        self.hint_target_gid = prev_tgid;
                                        if let Some(h) = h_opt {
                                            let eff_rte =
                                                if is_self_te { &imp.block.target } else { rte };
                                            self.sema.unify_type_expr(
                                                eff_rte, h, &all_gens, &mut inf_t, &mut inf_c,
                                                imp.mod_id, None,
                                            );
                                        }
                                    }
                                }
                                if !inf_t.is_empty() || !inf_c.is_empty() {
                                    let self_ty_opt = self.try_resolve_under(
                                        &imp.block.target,
                                        imp.mod_id,
                                        None,
                                        None,
                                        &inf_t,
                                        &inf_c,
                                    );
                                    if let Some(rt) = self.try_resolve_under(
                                        ret_te,
                                        imp.mod_id,
                                        self_ty_opt,
                                        None,
                                        &inf_t,
                                        &inf_c,
                                    ) {
                                        hint_ty = Some(rt);
                                    }
                                }
                            }
                        }
                        if ann_ty.is_none()
                            && hint_ty.is_none()
                            && self.provisional_try_ret.is_none()
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && matches!(
                                self.sema.types.get(self.ret_ty),
                                TypeKind::Enum(et)
                                    if et.variants.iter().any(|v| v.name == "Err" && v.fields.len() == 1)
                            )
                        {
                            let rem = &block.stmts[stmt_idx + 1..];
                            let has_direct_try = rem.iter().any(|rs| {
                            matches!(
                                &rs.kind,
                                StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::Try(inner),
                                        ..
                                    },
                                    ..
                                } if is_var_path(inner, name)
                            ) || matches!(
                                &rs.kind,
                                StmtKind::Let {
                                    init: Some(Expr {
                                        kind: ExprKind::Try(inner),
                                        ..
                                    }),
                                    ..
                                } if is_var_path(inner, name)
                            )
                        }) || block.tail.as_deref().is_some_and(
                            |t| matches!(&t.kind, ExprKind::Try(inner) if is_var_path(inner, name)),
                        );
                            if has_direct_try {
                                self.provisional_try_ret = Some(self.ret_ty);
                                if self.provisional_result_err.is_none()
                                    && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                                    && let Some(ev) = et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                {
                                    self.provisional_result_err = Some(ev.fields[0].ty);
                                }
                                set_prov_try = true;
                            } else if self.try_err_hint.is_none()
                                && let Some(Expr {
                                    kind: ExprKind::StructLit { fields, .. },
                                    ..
                                }) = init.as_ref()
                            {
                                let is_tried_field = |e: &Expr| -> bool {
                                    matches!(
                                        &e.kind,
                                        ExprKind::Try(inner)
                                            if matches!(
                                                &inner.kind,
                                                ExprKind::Field {
                                                    base,
                                                    field: FieldName::Named(fnm),
                                                } if is_var_path(base, name)
                                                    && fields.iter().any(|(f, _)| f == fnm)
                                            )
                                    )
                                };
                                let has_field_try =
                                    rem.iter().any(|rs| match &rs.kind {
                                        StmtKind::Expr { expr, .. } => is_tried_field(expr),
                                        StmtKind::Let { init: Some(e), .. } => is_tried_field(e),
                                        _ => false,
                                    }) || block.tail.as_deref().is_some_and(is_tried_field);
                                if has_field_try
                                    && let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty)
                                    && let Some(ev) = et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                {
                                    self.try_err_hint = Some(ev.fields[0].ty);
                                    set_prov_try = true;
                                }
                            }
                        }
                        let is_async_or_pinned_async = |e: &Expr| -> bool {
                            let mut cur = e;
                            loop {
                                match &cur.kind {
                                    ExprKind::Async { .. } => return true,
                                    ExprKind::MethodCall {
                                        receiver, method, ..
                                    } if method == "fuse" => cur = receiver,
                                    ExprKind::Call { callee, args }
                                        if args.len() == 1
                                            && matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if matches!(segs.last().map(String::as_str), Some("new" | "new_unchecked"))
                                            ) =>
                                    {
                                        cur = &args[0];
                                    }
                                    ExprKind::StructLit { path, fields, .. }
                                        if path.last().map(String::as_str) == Some("Pin")
                                            && fields.len() == 1
                                            && fields[0].0 == "pointer" =>
                                    {
                                        cur = &fields[0].1;
                                    }
                                    ExprKind::Unary {
                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                        expr,
                                    } => cur = expr,
                                    ExprKind::Block { block, .. }
                                        if block.stmts.is_empty() && block.tail.is_some() =>
                                    {
                                        cur = block.tail.as_deref().unwrap();
                                    }
                                    _ => return false,
                                }
                            }
                        };
                        let is_fut_map_path = matches!(
                            &init,
                            Some(Expr {
                                kind: ExprKind::MethodCall { method, args, .. },
                                ..
                            }) if method == "map"
                                && args.len() == 1
                                && matches!(&args[0].kind, ExprKind::Path { .. })
                        );
                        if ann_ty.is_none()
                            && hint_ty.is_none()
                            && self.provisional_result_err.is_none()
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && let Some(ie) = init
                            && (is_async_or_pinned_async(ie) || is_fut_map_path)
                            && let Some(fut_tid) = self.sema.core_future_trait_id()
                        {
                            fn peel_pin_var(e: &Expr) -> Option<&Expr> {
                                if matches!(e.kind, ExprKind::Path { .. }) {
                                    return Some(e);
                                }
                                if let ExprKind::Block { block, .. } = &e.kind {
                                    if block.stmts.is_empty()
                                        && let Some(t) = block.tail.as_deref()
                                    {
                                        return peel_pin_var(t);
                                    }
                                    for st in &block.stmts {
                                        if let StmtKind::Let { init: Some(ie), .. } = &st.kind
                                            && matches!(ie.kind, ExprKind::Path { .. })
                                        {
                                            return Some(ie);
                                        }
                                    }
                                }
                                if let ExprKind::Call { callee, args } = &e.kind
                                    && args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, .. }
                                            if matches!(segs.last().map(String::as_str), Some("new" | "new_unchecked"))
                                    )
                                {
                                    let inner = match &args[0].kind {
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr,
                                        } => expr.as_ref(),
                                        _ => &args[0],
                                    };
                                    return peel_pin_var(inner);
                                }
                                if let ExprKind::StructLit { path, fields, .. } = &e.kind
                                    && path.last().map(String::as_str) == Some("Pin")
                                    && fields.len() == 1
                                    && fields[0].0 == "pointer"
                                {
                                    let inner = match &fields[0].1.kind {
                                        ExprKind::Unary {
                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                            expr,
                                        } => expr.as_ref(),
                                        _ => &fields[0].1,
                                    };
                                    return peel_pin_var(inner);
                                }
                                None
                            }
                            fn find_try_join_peer<'b>(
                                e: &'b Expr,
                                name: &str,
                                in_or_select_match: bool,
                                in_try: bool,
                            ) -> Option<(&'b Expr, bool, bool)> {
                                match &e.kind {
                                    ExprKind::Call { callee, args } if args.len() == 2 => {
                                        let fname = match &callee.kind {
                                            ExprKind::Path { segs, .. } => {
                                                segs.last().map(String::as_str)
                                            }
                                            _ => None,
                                        };
                                        if fname == Some("try_join") {
                                            let a0 = peel_pin_var(&args[0]);
                                            let a1 = peel_pin_var(&args[1]);
                                            if a0.is_some_and(|x| is_var_path(x, name)) {
                                                return Some((
                                                    a1.unwrap_or(&args[1]),
                                                    false,
                                                    in_try,
                                                ));
                                            }
                                            if a1.is_some_and(|x| is_var_path(x, name)) {
                                                return Some((
                                                    a0.unwrap_or(&args[0]),
                                                    false,
                                                    in_try,
                                                ));
                                            }
                                        }
                                        if in_or_select_match && fname == Some("select") {
                                            let a0 = peel_pin_var(&args[0]);
                                            let a1 = peel_pin_var(&args[1]);
                                            if a0.is_some_and(|x| is_var_path(x, name))
                                                && let Some(peer) = a1
                                            {
                                                return Some((peer, true, in_try));
                                            }
                                            if a1.is_some_and(|x| is_var_path(x, name))
                                                && let Some(peer) = a0
                                            {
                                                return Some((peer, true, in_try));
                                            }
                                        }
                                        args.iter().find_map(|a| {
                                            find_try_join_peer(a, name, in_or_select_match, false)
                                        })
                                    }
                                    ExprKind::Match { scrutinee, arms } => {
                                        let has_either_or = arms.iter().any(|arm| {
                                            matches!(&arm.pat.kind, PatKind::Or(ps)
                                                if ps.iter().any(|p| matches!(&p.kind, PatKind::TupleStruct { path, .. } if path.last().map(String::as_str) == Some("Left")))
                                                    && ps.iter().any(|p| matches!(&p.kind, PatKind::TupleStruct { path, .. } if path.last().map(String::as_str) == Some("Right"))))
                                        });
                                        find_try_join_peer(scrutinee, name, has_either_or, false)
                                    }
                                    ExprKind::Assign { rhs, .. } => {
                                        find_try_join_peer(rhs, name, in_or_select_match, false)
                                    }
                                    ExprKind::Try(base) => {
                                        find_try_join_peer(base, name, in_or_select_match, true)
                                    }
                                    ExprKind::Field { base, .. }
                                    | ExprKind::Unary { expr: base, .. } => {
                                        find_try_join_peer(base, name, in_or_select_match, in_try)
                                    }
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args,
                                        ..
                                    } => {
                                        if matches!(method.as_str(), "try_join" | "race")
                                            && args.is_empty()
                                            && let ExprKind::Tuple(es) = &receiver.kind
                                            && es.len() == 2
                                        {
                                            let same_out = method == "race";
                                            let a0 = peel_pin_var(&es[0]);
                                            let a1 = peel_pin_var(&es[1]);
                                            if a0.is_some_and(|x| is_var_path(x, name)) {
                                                return Some((
                                                    a1.unwrap_or(&es[1]),
                                                    same_out,
                                                    in_try,
                                                ));
                                            }
                                            if a1.is_some_and(|x| is_var_path(x, name)) {
                                                return Some((
                                                    a0.unwrap_or(&es[0]),
                                                    same_out,
                                                    in_try,
                                                ));
                                            }
                                        }
                                        find_try_join_peer(
                                            receiver,
                                            name,
                                            in_or_select_match,
                                            in_try,
                                        )
                                        .or_else(|| {
                                            args.iter().find_map(|a| {
                                                find_try_join_peer(
                                                    a,
                                                    name,
                                                    in_or_select_match,
                                                    false,
                                                )
                                            })
                                        })
                                    }
                                    _ => None,
                                }
                            }
                            let rem = &block.stmts[stmt_idx + 1..];
                            let peer_opt = rem
                                .iter()
                                .find_map(|rs| match &rs.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        find_try_join_peer(expr, name, false, false)
                                    }
                                    StmtKind::Let { init: Some(e), .. } => {
                                        find_try_join_peer(e, name, false, false)
                                    }
                                    _ => None,
                                })
                                .or_else(|| {
                                    block
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_try_join_peer(t, name, false, false))
                                });
                            if let Some((peer, is_same_out_select, is_tried_tj)) = peer_opt {
                                if let Some(peer_ty) = self.quick_infer_expr_ty(peer)
                                    && let Some(out_ty) = self.sema.resolve_assoc_type(
                                        peer_ty,
                                        Some(fut_tid),
                                        "Output",
                                    )
                                {
                                    if is_same_out_select && self.arg_future_output.is_none() {
                                        self.arg_future_output = Some(out_ty);
                                        set_prov_try = true;
                                    }
                                    if let TypeKind::Enum(et) = self.sema.types.get(out_ty)
                                        && let Some(ev) = et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    {
                                        self.provisional_result_err = Some(ev.fields[0].ty);
                                        set_prov_try = true;
                                    }
                                } else if is_same_out_select
                                    && self.arg_future_output.is_none()
                                    && let ExprKind::Path { segs: psegs, .. } = &peer.kind
                                    && psegs.len() == 1
                                    && let Some(peer_init) =
                                        rem.iter().find_map(|rs| match &rs.kind {
                                            StmtKind::Let {
                                                pat,
                                                init: Some(pi),
                                                ..
                                            } if matches!(
                                                &pat.kind,
                                                PatKind::Ident { name: pn, subpat: None, .. }
                                                    if pn == &psegs[0]
                                            ) =>
                                            {
                                                Some(pi)
                                            }
                                            _ => None,
                                        })
                                    && let ExprKind::MethodCall {
                                        receiver: cur_r,
                                        method: cur_m,
                                        args: cur_a,
                                        ..
                                    } = &ie.kind
                                    && cur_m == "map"
                                    && cur_a.len() == 1
                                    && let ExprKind::Path {
                                        segs: cur_vs,
                                        parent_ty_args: cur_pta,
                                        ty_args: cur_ta,
                                    } = &cur_a[0].kind
                                    && cur_pta.is_empty()
                                    && cur_ta.is_empty()
                                    && let ExprKind::MethodCall {
                                        receiver: peer_r,
                                        method: peer_m,
                                        args: peer_a,
                                        ..
                                    } = &peer_init.kind
                                    && peer_m == "map"
                                    && peer_a.len() == 1
                                    && let ExprKind::Path {
                                        segs: peer_vs,
                                        parent_ty_args: peer_pta,
                                        ty_args: peer_ta,
                                    } = &peer_a[0].kind
                                    && peer_pta.is_empty()
                                    && peer_ta.is_empty()
                                    && let Some((g1, v1_idx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(cur_vs, self.mod_id)
                                    && let Some((g2, v2_idx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(peer_vs, self.mod_id)
                                    && g1 == g2
                                    && let Some(cur_rty) = self.quick_infer_expr_ty(cur_r)
                                    && let Some(cur_out) = self.sema.resolve_assoc_type(
                                        cur_rty,
                                        Some(fut_tid),
                                        "Output",
                                    )
                                    && let Some(peer_rty) = self.quick_infer_expr_ty(peer_r)
                                    && let Some(peer_out) = self.sema.resolve_assoc_type(
                                        peer_rty,
                                        Some(fut_tid),
                                        "Output",
                                    )
                                {
                                    let gtpl = self.sema.generic_types[g1.0 as usize].clone();
                                    if let crate::rust::sema::generics::GenericTypeKind::Enum(
                                        ref ed,
                                    ) = gtpl.kind
                                    {
                                        let mut inf_t = BTreeMap::new();
                                        let mut inf_c = BTreeMap::new();
                                        for (v_idx, out_t) in
                                            [(v1_idx, cur_out), (v2_idx, peer_out)]
                                        {
                                            if let Some(v) = ed.variants.get(v_idx)
                                                && let StructKind::Tuple(ref ftes) = v.kind
                                                && ftes.len() == 1
                                            {
                                                self.sema.unify_type_expr(
                                                    &ftes[0].ty,
                                                    out_t,
                                                    &gtpl.generics,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    gtpl.mod_id,
                                                    None,
                                                );
                                            }
                                        }
                                        if let Ok((_, margs)) = self.finalize_generic_bindings(
                                            &gtpl.name,
                                            &gtpl.generics,
                                            &inf_t,
                                            &inf_c,
                                            gtpl.mod_id,
                                            st.span,
                                        ) && let Ok(enum_ty) = self
                                            .sema
                                            .instantiate_generic_type_mono(g1, margs, st.span)
                                        {
                                            self.arg_future_output = Some(enum_ty);
                                            set_prov_try = true;
                                        }
                                    }
                                } else if is_tried_tj
                                    && !is_same_out_select
                                    && let TypeKind::Enum(ret_et) =
                                        self.sema.types.get(self.ret_ty).clone()
                                    && let Some(ev) = ret_et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                {
                                    self.provisional_result_err = Some(ev.fields[0].ty);
                                    set_prov_try = true;
                                }
                            } else if self.provisional_result_err.is_none()
                                && is_async_or_pinned_async(ie)
                                && let Some(err_ty) = rem.iter().find_map(|rs| {
                                    let expr = match &rs.kind {
                                        StmtKind::Expr { expr, .. } => expr,
                                        StmtKind::Let { init: Some(e), .. } => e,
                                        _ => return None,
                                    };
                                    let ExprKind::IfLet {
                                        pat: il_pat,
                                        scrutinee: il_scrut,
                                        then_blk,
                                        ..
                                    } = &expr.kind
                                    else {
                                        return None;
                                    };
                                    let ExprKind::Field {
                                        base,
                                        field: FieldName::Named(fnm),
                                    } = &il_scrut.kind
                                    else {
                                        return None;
                                    };
                                    if fnm != "await" || !is_var_path(base, name) {
                                        return None;
                                    }
                                    let PatKind::TupleStruct { path, elems, .. } = &il_pat.kind
                                    else {
                                        return None;
                                    };
                                    if path.last().map(String::as_str) != Some("Err")
                                        || elems.len() != 1
                                    {
                                        return None;
                                    }
                                    let PatKind::Ident {
                                        name: err_var,
                                        subpat: None,
                                        ..
                                    } = &elems[0].kind
                                    else {
                                        return None;
                                    };
                                    self.infer_local_hint(
                                        err_var,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        None,
                                    )
                                })
                            {
                                self.provisional_result_err = Some(err_ty);
                                set_prov_try = true;
                            } else if self.provisional_result_ok.is_none()
                                && let Some(sel_outer) = {
                                    let mut cur_e = block.tail.as_deref();
                                    let mut found = None;
                                    for _ in 0..4 {
                                        if let Some(Expr {
                                            kind: ExprKind::Block { block: b, .. },
                                            ..
                                        }) = cur_e
                                        {
                                            if matches!(
                                                b.tail.as_deref(),
                                                Some(Expr {
                                                    kind: ExprKind::Match { scrutinee, .. },
                                                    ..
                                                }) if is_var_path(scrutinee, "__select_result")
                                            ) {
                                                found = Some(b);
                                                break;
                                            }
                                            cur_e = b.tail.as_deref();
                                        } else {
                                            break;
                                        }
                                    }
                                    found
                                }
                                && let Some(Expr {
                                    kind:
                                        ExprKind::Match {
                                            scrutinee: sel_scrut,
                                            arms: sel_arms,
                                        },
                                    ..
                                }) = sel_outer.tail.as_deref()
                                && is_var_path(sel_scrut, "__select_result")
                                && let Some(sel_inner) =
                                    sel_outer.stmts.iter().find_map(|st| match &st.kind {
                                        StmtKind::Let {
                                            pat:
                                                Pat {
                                                    kind: PatKind::Ident { name: sn, .. },
                                                    ..
                                                },
                                            init:
                                                Some(Expr {
                                                    kind: ExprKind::Block { block: sb, .. },
                                                    ..
                                                }),
                                            ..
                                        } if sn == "__select_result" => Some(sb),
                                        _ => None,
                                    })
                            {
                                // Check `futures::select!` / `select_biased!` tail where `name` is
                                // polled and its arm does `result?` while a peer arm has a concrete type.
                                let my_vname = sel_inner
                                    .stmts
                                    .iter()
                                    .find_map(|sst| {
                                        if let StmtKind::Let {
                                            pat:
                                                Pat {
                                                    kind: PatKind::Ident { name: vn, .. },
                                                    ..
                                                },
                                            init: Some(fie),
                                            ..
                                        } = &sst.kind
                                            && vn.starts_with('_')
                                            && !vn.starts_with("__")
                                            && ast_util::expr_mentions_ident(fie, name)
                                        {
                                            Some(vn.clone())
                                        } else {
                                            None
                                        }
                                    })
                                    .or_else(|| {
                                        sel_inner.stmts.iter().find_map(|sst| {
                                            if let StmtKind::Let {
                                                pat:
                                                    Pat {
                                                        kind: PatKind::Ident { name: pfn, .. },
                                                        ..
                                                    },
                                                init:
                                                    Some(Expr {
                                                        kind: ExprKind::Closure { body: pfb, .. },
                                                        ..
                                                    }),
                                                ..
                                            } = &sst.kind
                                                && pfn == "__poll_fn"
                                                && let ExprKind::Block { block: pb, .. } = &pfb.kind
                                            {
                                                pb.stmts.iter().find_map(|pst| {
                                                    if let StmtKind::Let {
                                                        pat:
                                                            Pat {
                                                                kind:
                                                                    PatKind::Ident { name: vn, .. },
                                                                ..
                                                            },
                                                        init: Some(fie),
                                                        ..
                                                    } = &pst.kind
                                                        && vn.starts_with('_')
                                                        && !vn.starts_with("__")
                                                        && ast_util::expr_mentions_ident(fie, name)
                                                    {
                                                        Some(vn.clone())
                                                    } else {
                                                        None
                                                    }
                                                })
                                            } else {
                                                None
                                            }
                                        })
                                    });
                                let arm_tries_res = my_vname.as_deref().is_some_and(|vn| {
                                    sel_arms.iter().any(|a| {
                                        matches!(
                                            &a.pat.kind,
                                            PatKind::TupleStruct { path, elems, .. }
                                                if path.last().map(String::as_str) == Some(vn)
                                                    && elems.len() == 1
                                                    && matches!(
                                                        &elems[0].kind,
                                                        PatKind::Ident { name: rn, .. }
                                                            if matches!(&a.body.kind, ExprKind::Try(ti) if is_var_path(ti, rn))
                                                    )
                                        )
                                    })
                                });
                                if arm_tries_res {
                                    let rmark = self.hint_env.len();
                                    for rst in rem {
                                        if let StmtKind::Let {
                                            pat: rpat,
                                            init: Some(rie),
                                            ..
                                        } = &rst.kind
                                            && !ast_util::pat_binds_name(rpat, name)
                                            && let Some(rt) = self.quick_infer_expr_ty(rie)
                                        {
                                            self.push_pat_hint_bindings(rpat, rt, name);
                                        }
                                    }
                                    let peer_arm_ty = block
                                        .tail
                                        .as_deref()
                                        .and_then(|t| self.quick_infer_expr_ty(t));
                                    self.hint_env.truncate(rmark);
                                    if let Some(pt) = peer_arm_ty
                                        && !self.sema.types.is_unsized(pt)
                                    {
                                        self.provisional_result_ok = Some(pt);
                                        set_prov_try = true;
                                    }
                                }
                            }
                            if self.provisional_result_err.is_none()
                                && self.arg_future_output.is_none()
                                && let Some(fut_ty) = self.infer_local_hint(
                                    name,
                                    rem,
                                    block.tail.as_deref(),
                                    expected,
                                )
                                && matches!(self.sema.types.get(fut_ty), TypeKind::DynTrait(_))
                                && let Some(out_ty) =
                                    self.sema
                                        .resolve_assoc_type(fut_ty, Some(fut_tid), "Output")
                            {
                                self.arg_future_output = Some(out_ty);
                                if let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone() {
                                    if let Some(ev) = et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    {
                                        self.provisional_result_err = Some(ev.fields[0].ty);
                                    }
                                    if self.provisional_result_ok.is_none()
                                        && let Some(ov) = et
                                            .variants
                                            .iter()
                                            .find(|v| v.name == "Ok" && v.fields.len() == 1)
                                    {
                                        self.provisional_result_ok = Some(ov.fields[0].ty);
                                    }
                                }
                                set_prov_try = true;
                            }
                        }
                        if ann_ty.is_none()
                            && hint_ty.is_none()
                            && self.layer_subscriber_hint.is_none()
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && let Some(ie) = init
                        {
                            fn expr_contains_layer_ctor(e: &Expr) -> bool {
                                let mut cur = e;
                                while let ExprKind::MethodCall { receiver, .. } = &cur.kind {
                                    cur = receiver;
                                }
                                if let ExprKind::Call { callee, args } = &cur.kind
                                    && args.is_empty()
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, ty_args, .. }
                                            if ty_args.is_empty()
                                                && segs.last().map(String::as_str) == Some("layer")
                                    )
                                {
                                    return true;
                                }
                                match &e.kind {
                                    ExprKind::If {
                                        then_blk,
                                        else_expr,
                                        ..
                                    }
                                    | ExprKind::IfLet {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } => {
                                        then_blk.stmts.iter().any(|s| match &s.kind {
                                            StmtKind::Let { init: Some(i), .. } => {
                                                expr_contains_layer_ctor(i)
                                            }
                                            StmtKind::Expr { expr, .. } => {
                                                expr_contains_layer_ctor(expr)
                                            }
                                            _ => false,
                                        }) || then_blk
                                            .tail
                                            .as_deref()
                                            .is_some_and(expr_contains_layer_ctor)
                                            || else_expr
                                                .as_deref()
                                                .is_some_and(expr_contains_layer_ctor)
                                    }
                                    ExprKind::Block { block, .. } => {
                                        block.stmts.iter().any(|s| match &s.kind {
                                            StmtKind::Let { init: Some(i), .. } => {
                                                expr_contains_layer_ctor(i)
                                            }
                                            StmtKind::Expr { expr, .. } => {
                                                expr_contains_layer_ctor(expr)
                                            }
                                            _ => false,
                                        }) || block
                                            .tail
                                            .as_deref()
                                            .is_some_and(expr_contains_layer_ctor)
                                    }
                                    _ => false,
                                }
                            }
                            let is_layer_ctor = expr_contains_layer_ctor(ie);
                            let is_then_generic_fn = matches!(
                                &ie.kind,
                                ExprKind::MethodCall { method, args, .. }
                                    if method == "then"
                                        && args.len() == 1
                                        && matches!(
                                            &args[0].kind,
                                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                                if parent_ty_args.is_empty()
                                                    && ty_args.is_empty()
                                                    && self
                                                        .sema
                                                        .resolve_generic_fn_path(segs, self.mod_id)
                                                        .is_some_and(|gfid| {
                                                            self.sema.generic_fns[gfid.0 as usize]
                                                                .decl
                                                                .generics
                                                                .len()
                                                                == 1
                                                        })
                                        )
                            );
                            if is_layer_ctor || is_then_generic_fn {
                                fn find_with_recv<'b>(e: &'b Expr, var: &str) -> Option<&'b Expr> {
                                    match &e.kind {
                                        ExprKind::Try(inner) => find_with_recv(inner, var),
                                        ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } => {
                                            if method == "with"
                                                && args.len() == 1
                                                && is_var_path(&args[0], var)
                                            {
                                                return Some(receiver.as_ref());
                                            }
                                            find_with_recv(receiver, var).or_else(|| {
                                                args.iter().find_map(|a| find_with_recv(a, var))
                                            })
                                        }
                                        ExprKind::Match { scrutinee, arms } => {
                                            find_with_recv(scrutinee, var).or_else(|| {
                                                arms.iter()
                                                    .find_map(|a| find_with_recv(&a.body, var))
                                            })
                                        }
                                        ExprKind::Block { block, .. } => block
                                            .stmts
                                            .iter()
                                            .find_map(|s| match &s.kind {
                                                StmtKind::Expr { expr, .. } => {
                                                    find_with_recv(expr, var)
                                                }
                                                StmtKind::Let { init: Some(i), .. } => {
                                                    find_with_recv(i, var)
                                                }
                                                _ => None,
                                            })
                                            .or_else(|| {
                                                block
                                                    .tail
                                                    .as_deref()
                                                    .and_then(|t| find_with_recv(t, var))
                                            }),
                                        _ => None,
                                    }
                                }
                                fn collect_pat_names<'b>(p: &'b Pat, out: &mut Vec<&'b str>) {
                                    match &p.kind {
                                        PatKind::Ident { name, subpat, .. } => {
                                            out.push(name.as_str());
                                            if let Some(sp) = subpat {
                                                collect_pat_names(sp, out);
                                            }
                                        }
                                        PatKind::Tuple { elems, .. }
                                        | PatKind::TupleStruct { elems, .. } => {
                                            for e in elems {
                                                collect_pat_names(e, out);
                                            }
                                        }
                                        PatKind::Ref { inner, .. } => collect_pat_names(inner, out),
                                        _ => {}
                                    }
                                }
                                let rem = &block.stmts[stmt_idx + 1..];
                                let mut aliases: Vec<&str> = vec![name.as_str()];
                                let mut wrecv_found: Option<&Expr> = None;
                                let layer_env_mark = self.hint_env.len();
                                for rs in rem {
                                    match &rs.kind {
                                        StmtKind::Expr { expr, .. } => {
                                            if let Some(wr) =
                                                aliases.iter().find_map(|v| find_with_recv(expr, v))
                                            {
                                                wrecv_found = Some(wr);
                                                break;
                                            }
                                        }
                                        StmtKind::Let {
                                            pat,
                                            ty: lty,
                                            init: Some(e),
                                            ..
                                        } => {
                                            if let Some(wr) =
                                                aliases.iter().find_map(|v| find_with_recv(e, v))
                                            {
                                                wrecv_found = Some(wr);
                                                break;
                                            }
                                            if aliases
                                                .iter()
                                                .any(|v| ast_util::expr_mentions_ident(e, v))
                                            {
                                                collect_pat_names(pat, &mut aliases);
                                            }
                                            let bty = lty
                                                .as_ref()
                                                .filter(|te| !type_expr_has_infer(te))
                                                .and_then(|te| {
                                                    self.sema
                                                        .resolve_type(te, self.mod_id, self.self_ty)
                                                        .ok()
                                                })
                                                .or_else(|| self.quick_infer_expr_ty(e));
                                            if let Some(bt) = bty {
                                                self.push_pat_hint_bindings(pat, bt, "");
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                if wrecv_found.is_none()
                                    && let Some(t) = block.tail.as_deref()
                                {
                                    wrecv_found = aliases.iter().find_map(|v| find_with_recv(t, v));
                                }
                                if let Some(wrecv) = wrecv_found {
                                    fn infer_with_chain_ty(
                                        this: &mut BodyChecker<'_>,
                                        e: &Expr,
                                    ) -> Option<TypeId> {
                                        if let Some(t) = this.quick_infer_expr_ty(e) {
                                            return Some(t);
                                        }
                                        if let ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            args,
                                            ..
                                        } = &e.kind
                                            && method == "with"
                                            && args.len() == 1
                                            && let Some(rty) = infer_with_chain_ty(this, receiver)
                                            && let Some(lty) = this.quick_infer_expr_ty(&args[0])
                                            && let Some((_, imp_subst, fdecl, _, fn_mod, _)) =
                                                this.sema.find_trait_impl_method(rty, "with", None)
                                            && let Some(ret_te) = &fdecl.ret
                                        {
                                            let mut inf_t = BTreeMap::new();
                                            let mut inf_c = BTreeMap::new();
                                            if let Some(FnParam::Typed { ty: pte, .. }) =
                                                fdecl.params.get(1)
                                            {
                                                this.sema.unify_type_expr(
                                                    pte,
                                                    lty,
                                                    &fdecl.generics,
                                                    &mut inf_t,
                                                    &mut inf_c,
                                                    fn_mod,
                                                    Some(rty),
                                                );
                                            }
                                            return this.try_resolve_under(
                                                ret_te,
                                                fn_mod,
                                                Some(rty),
                                                Some(&imp_subst),
                                                &inf_t,
                                                &inf_c,
                                            );
                                        }
                                        None
                                    }
                                    if let Some(sub_ty) = infer_with_chain_ty(self, wrecv) {
                                        self.layer_subscriber_hint = Some(sub_ty);
                                        set_prov_try = true;
                                    }
                                }
                                self.hint_env.truncate(layer_env_mark);
                            }
                        }
                        let mut partial_sv_defer: Option<(GenericTypeId, u64, TypeId)> = None;
                        if !did_recheck
                            && ann_ty.is_none()
                            && else_blk.is_none()
                            && let Some(pt) = partial_ann
                            && let Some(ie) = init
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && let TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } = &pt.kind
                            && pargs.len() == 1
                            && let GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Array(elem_te, len_expr),
                                ..
                            }) = &pargs[0]
                            && type_expr_has_infer(elem_te)
                            && let Some(sv_gid) =
                                self.sema.resolve_generic_type_path(psegs, self.mod_id)
                            && stmts_have_push_on(
                                name,
                                &block.stmts[stmt_idx + 1..],
                                block.tail.as_deref(),
                            )
                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                len_expr,
                                Some(TY_USIZE),
                                self.mod_id,
                                self.self_ty,
                            )
                            && let Some(alen) = cv.as_i128().filter(|&v| v >= 0).map(|v| v as u64)
                        {
                            if matches!(elem_te.kind, TypeExprKind::Infer) {
                                let is_empty_sv_init = matches!(
                                    &ie.kind,
                                    ExprKind::Call { callee, args }
                                        if args.is_empty()
                                            && matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if matches!(
                                                        segs.last().map(String::as_str),
                                                        Some("new" | "default")
                                                    )
                                            )
                                );
                                if is_empty_sv_init {
                                    if let Some(elem) = self
                                        .scan_stmts_for_method_args(
                                            name,
                                            &["push"],
                                            1,
                                            &block.stmts[stmt_idx + 1..],
                                            block.tail.as_deref(),
                                            false,
                                        )
                                        .map(|ts| ts[0])
                                        .filter(|&e| !self.sema.types.is_unsized(e))
                                        && let arr_ty = self.sema.types.intern_array(elem, alen)
                                        && let Ok(sv_ty) = self.sema.instantiate_generic_type_mono(
                                            sv_gid,
                                            vec![MonoArg::Type(arr_ty)],
                                            ie.span,
                                        )
                                    {
                                        ann_ty = Some(sv_ty);
                                    } else {
                                        let ph_arr = self.sema.types.intern_array(TY_UNIT, alen);
                                        partial_sv_defer = Some((sv_gid, alen, ph_arr));
                                    }
                                }
                            } else if let TypeExprKind::Tuple(pts) = &elem_te.kind {
                                fn find_smallvec_push_arg(e: &Expr) -> Option<&Expr> {
                                    match &e.kind {
                                        ExprKind::Block { block, .. } => {
                                            for st in &block.stmts {
                                                if let StmtKind::Expr { expr, .. } = &st.kind
                                                    && let Some(a) = find_smallvec_push_arg(expr)
                                                {
                                                    return Some(a);
                                                }
                                            }
                                            block.tail.as_deref().and_then(find_smallvec_push_arg)
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => then_blk
                                            .stmts
                                            .iter()
                                            .find_map(|st| match &st.kind {
                                                StmtKind::Expr { expr, .. } => {
                                                    find_smallvec_push_arg(expr)
                                                }
                                                _ => None,
                                            })
                                            .or_else(|| {
                                                then_blk
                                                    .tail
                                                    .as_deref()
                                                    .and_then(find_smallvec_push_arg)
                                            })
                                            .or_else(|| {
                                                else_expr
                                                    .as_deref()
                                                    .and_then(find_smallvec_push_arg)
                                            }),
                                        ExprKind::MethodCall { method, args, .. }
                                            if method == "push" && args.len() == 1 =>
                                        {
                                            Some(&args[0])
                                        }
                                        _ => None,
                                    }
                                }
                                if let Some(parg) = find_smallvec_push_arg(ie) {
                                    let mut tup_slots = Vec::with_capacity(pts.len());
                                    let parg_elems = match &parg.kind {
                                        ExprKind::Tuple(es) if es.len() == pts.len() => {
                                            Some(es.as_slice())
                                        }
                                        _ => None,
                                    };
                                    for (j, pt_j) in pts.iter().enumerate() {
                                        let slot_ty = if !type_expr_has_infer(pt_j) {
                                            self.sema
                                                .resolve_type(pt_j, self.mod_id, self.self_ty)
                                                .ok()
                                        } else {
                                            None
                                        }
                                        .or_else(|| {
                                            parg_elems
                                                .and_then(|es| self.quick_infer_expr_ty(&es[j]))
                                        })
                                        .unwrap_or(TY_UNIT);
                                        tup_slots.push(slot_ty);
                                    }
                                    let ph_tup = self.sema.types.intern_tuple(tup_slots);
                                    let ph_arr = self.sema.types.intern_array(ph_tup, alen);
                                    partial_sv_defer = Some((sv_gid, alen, ph_arr));
                                }
                            }
                        }
                        if !did_recheck
                            && ann_ty.is_none()
                            && (partial_ann.is_none() || partial_sv_defer.is_some())
                            && else_blk.is_none()
                            && let Some(ie) = init
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && let Some((cgid, is_fut_container)) = partial_sv_defer
                                .map(|(g, _, _)| (g, false))
                                .or_else(|| self.untyped_deferred_container_gid(ie))
                            && {
                                if partial_sv_defer.is_some() {
                                    true
                                } else {
                                    let is_opt = Some(cgid) == self.sema.core_option_gid();
                                    if is_opt {
                                        hint_ty.is_none()
                                            && stmts_have_assign_on(
                                                name,
                                                &block.stmts[stmt_idx + 1..],
                                                block.tail.as_deref(),
                                            )
                                    } else {
                                        hint_ty.is_none_or(|ht| {
                                            self.sema.mono_type_origin.get(&ht).map(|(g, _)| *g)
                                                != Some(self.unwrap_generic_type_alias(cgid))
                                        }) && (stmts_have_push_on(
                                            name,
                                            &block.stmts[stmt_idx + 1..],
                                            block.tail.as_deref(),
                                        ) || (Some(cgid) == self.sema.core_vec_gid()
                                            && stmts_have_mut_ref_on(
                                                name,
                                                &block.stmts[stmt_idx + 1..],
                                                block.tail.as_deref(),
                                            )))
                                    }
                                }
                            }
                            && let Some(ph_elem) = if let Some((_, _, ph_arr)) = partial_sv_defer {
                                Some(ph_arr)
                            } else if is_fut_container {
                                let ph_out = if !self.is_inferring_ret
                                    && let TypeKind::Enum(ret_et) =
                                        self.sema.types.get(self.ret_ty).clone()
                                    && let Some(ev) = ret_et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    && let Some(rgid) = self.sema.core_result_gid()
                                {
                                    fn block_uses_var_with_result_task_enum(
                                        stmts: &[Stmt],
                                        name: &str,
                                    ) -> bool {
                                        fn expr_has_map(e: &Expr, name: &str) -> bool {
                                            match &e.kind {
                                                ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args,
                                                    ..
                                                } => {
                                                    if method == "map"
                                                        && args.len() == 1
                                                        && matches!(
                                                            &args[0].kind,
                                                            ExprKind::Path { segs, .. }
                                                                if segs.len() >= 2
                                                        )
                                                        && ast_util::expr_mentions_ident(
                                                            receiver, name,
                                                        )
                                                    {
                                                        return true;
                                                    }
                                                    expr_has_map(receiver, name)
                                                        || args
                                                            .iter()
                                                            .any(|a| expr_has_map(a, name))
                                                }
                                                ExprKind::Tuple(es) => {
                                                    es.iter().any(|x| expr_has_map(x, name))
                                                }
                                                ExprKind::Field { base, .. }
                                                | ExprKind::Unary { expr: base, .. }
                                                | ExprKind::Try(base) => expr_has_map(base, name),
                                                ExprKind::Block { block, .. }
                                                | ExprKind::Loop { body: block, .. }
                                                | ExprKind::While { body: block, .. }
                                                | ExprKind::WhileLet { body: block, .. } => {
                                                    block_uses_var_with_result_task_enum(
                                                        &block.stmts,
                                                        name,
                                                    ) || block
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(|t| expr_has_map(t, name))
                                                }
                                                _ => false,
                                            }
                                        }
                                        let has_res_enum = stmts.iter().any(|st| {
                                            matches!(
                                                &st.kind,
                                                StmtKind::Item(Item {
                                                    kind: ItemKind::Enum(ed),
                                                    ..
                                                }) if ed.variants.iter().any(|v| {
                                                    matches!(
                                                        &v.kind,
                                                        StructKind::Tuple(tfs)
                                                            if tfs.len() == 1
                                                                && matches!(
                                                                    &tfs[0].ty.kind,
                                                                    TypeExprKind::Path { segs, .. }
                                                                        if segs.last().map(String::as_str) == Some("Result")
                                                                )
                                                    )
                                                })
                                            )
                                        });
                                        let has_map_in_block =
                                            stmts.iter().any(|st| match &st.kind {
                                                StmtKind::Let { init: Some(e), .. }
                                                | StmtKind::Expr { expr: e, .. } => {
                                                    expr_has_map(e, name)
                                                }
                                                _ => false,
                                            });
                                        if has_res_enum && has_map_in_block {
                                            return true;
                                        }
                                        stmts.iter().any(|st| match &st.kind {
                                            StmtKind::Expr {
                                                expr:
                                                    Expr {
                                                        kind:
                                                            ExprKind::Loop { body, .. }
                                                            | ExprKind::While { body, .. }
                                                            | ExprKind::WhileLet { body, .. }
                                                            | ExprKind::Block { block: body, .. },
                                                        ..
                                                    },
                                                ..
                                            } => block_uses_var_with_result_task_enum(
                                                &body.stmts,
                                                name,
                                            ),
                                            _ => false,
                                        })
                                    }
                                    if block_uses_var_with_result_task_enum(
                                        &block.stmts[stmt_idx + 1..],
                                        name,
                                    ) {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                rgid,
                                                vec![
                                                    MonoArg::Type(TY_UNIT),
                                                    MonoArg::Type(ev.fields[0].ty),
                                                ],
                                                ie.span,
                                            )
                                            .unwrap_or(TY_UNIT)
                                    } else {
                                        TY_UNIT
                                    }
                                } else {
                                    TY_UNIT
                                };
                                let ph_gid = if self.sema.generic_types[cgid.0 as usize].name
                                    == "SelectAll"
                                {
                                    let sa_mod = self.sema.generic_types[cgid.0 as usize].mod_id;
                                    self.sema.modules[sa_mod]
                                        .parent
                                        .and_then(|pm| {
                                            self.sema.resolve_generic_type_path(
                                                &[String::from("Pending")],
                                                pm,
                                            )
                                        })
                                        .or_else(|| {
                                            self.sema.resolve_generic_type_path(
                                                &[
                                                    String::new(),
                                                    String::from("core"),
                                                    String::from("future"),
                                                    String::from("Pending"),
                                                ],
                                                self.mod_id,
                                            )
                                        })
                                } else {
                                    self.sema.resolve_generic_type_path(
                                        &[
                                            String::new(),
                                            String::from("core"),
                                            String::from("future"),
                                            String::from("Pending"),
                                        ],
                                        self.mod_id,
                                    )
                                };
                                ph_gid.and_then(|pgid| {
                                    self.sema
                                        .instantiate_generic_type_mono(
                                            pgid,
                                            vec![MonoArg::Type(ph_out)],
                                            ie.span,
                                        )
                                        .ok()
                                })
                            } else {
                                Some(TY_UNIT)
                            }
                            && let Ok(placeholder_vty) = self.sema.instantiate_generic_type_mono(
                                cgid,
                                vec![MonoArg::Type(ph_elem)],
                                ie.span,
                            )
                        {
                            let hpat = self.check_pat(pat, placeholder_vty)?;
                            if let HirPatKind::Binding { local: lid, .. } = hpat.kind {
                                self.expected_closure_sig = prev_csig;
                                if set_prov_try {
                                    self.provisional_try_ret = prev_prov_try;
                                    self.provisional_result_ok = prev_prov_ok;
                                    self.provisional_result_err = prev_prov_err;
                                    self.arg_future_output = prev_arg_rfo_let;
                                    self.layer_subscriber_hint = prev_layer_sub;
                                    self.try_err_hint = prev_try_err_let;
                                }
                                let provisional_result_ok = self.infer_vec_item_result_ok_hint(
                                    name,
                                    &block.stmts[stmt_idx + 1..],
                                    block.tail.as_deref(),
                                );
                                let hir_stmt_idx = stmts.len();
                                stmts.push(HirStmt::Let {
                                    pat: hpat,
                                    init: Some(HirExpr {
                                        kind: HirExprKind::Unit,
                                        ty: placeholder_vty,
                                        span: ie.span,
                                    }),
                                    span: st.span,
                                });
                                let allow_unit_fallback = Some(cgid) == self.sema.core_vec_gid()
                                    && !stmts_have_push_on(
                                        name,
                                        &block.stmts[stmt_idx + 1..],
                                        block.tail.as_deref(),
                                    );
                                self.deferred_empty_vecs.insert(
                                    lid,
                                    DeferredEmptyVec {
                                        container_gid: cgid,
                                        array_len: partial_sv_defer.map(|(_, n, _)| n),
                                        init_expr: ie.clone(),
                                        used_before_push: partial_sv_defer.is_some(),
                                        allow_unit_fallback,
                                        resolved_ty: None,
                                        resolved_init: None,
                                        provisional_result_ok,
                                    },
                                );
                                let scope_snap = self.scopes.last().cloned().unwrap_or_default();
                                let wl_snap = self.sema.mono_worklist.len();
                                block_deferred_vecs.push((
                                    lid,
                                    hir_stmt_idx,
                                    stmt_idx,
                                    wl_snap,
                                    scope_snap,
                                ));
                                continue;
                            }
                        }
                        let hir_init = match init {
                            Some(ie) => {
                                let check_res = (|| -> Result<HirExpr, RustError> {
                                    if ann_ty.is_none()
                                        && let Some(pt) = partial_ann
                                    {
                                        let seed = self
                                        .partial_type_seed_hint(pt, hint_ty)
                                        .filter(|&s| self.resolve_partial_type_expr(pt, s).is_ok())
                                        .or_else(|| self.infer_partial_collection_block_hint(pt, ie))
                                        .or_else(|| {
                                            // Standalone `&[_]` / `&mut [_]` annotation on `match` / `if`
                                            // (e.g. `let variants: &[_] = match self.variants { Some(ref v) => v, None => &[] };`).
                                            let TypeExprKind::Ref { mutable: rmut, inner } = &pt.kind
                                            else {
                                                return None;
                                            };
                                            let TypeExprKind::Slice(elem_te) = &inner.kind else {
                                                return None;
                                            };
                                            if !type_expr_has_infer(elem_te) {
                                                return None;
                                            }
                                            let peel_slice_elem = |this: &mut Self, ej: &Expr| -> Option<TypeId> {
                                                let is_empty_arr = match &ej.kind {
                                                    ExprKind::Unary {
                                                        op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                        expr,
                                                    } => matches!(&expr.kind, ExprKind::Array(es) if es.is_empty()),
                                                    ExprKind::Array(es) => es.is_empty(),
                                                    _ => false,
                                                };
                                                if is_empty_arr {
                                                    return None;
                                                }
                                                let et = this.quick_infer_expr_ty(ej)?;
                                                let inner = this.sema.types.deref_inner(et).unwrap_or(et);
                                                let unboxed = this.sema.box_inner_ty(inner).unwrap_or(inner);
                                                let elem = this.sema.vec_elem_ty(unboxed).or_else(|| {
                                                    match this.sema.types.get(unboxed) {
                                                        TypeKind::Slice(e) => Some(*e),
                                                        TypeKind::Array { elem: e, len } if *len > 0 => Some(*e),
                                                        _ => None,
                                                    }
                                                })?;
                                                let sl = this.sema.types.intern_slice(elem);
                                                Some(this.sema.types.intern_ref(*rmut, sl))
                                            };
                                            match &ie.kind {
                                                ExprKind::Match { scrutinee, arms } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    for arm in arms {
                                                        let body_e = match &arm.body.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                match block.tail.as_deref() {
                                                                    Some(t) => t,
                                                                    None => continue,
                                                                }
                                                            }
                                                            _ => &arm.body,
                                                        };
                                                        let mark = self.hint_env.len();
                                                        if let Some(st) = sty {
                                                            self.push_pat_hint_bindings(&arm.pat, st, "");
                                                        }
                                                        let found = peel_slice_elem(self, body_e);
                                                        self.hint_env.truncate(mark);
                                                        if found.is_some() {
                                                            return found;
                                                        }
                                                    }
                                                    None
                                                }
                                                ExprKind::If { then_blk, else_expr, .. } => {
                                                    then_blk
                                                        .tail
                                                        .as_deref()
                                                        .and_then(|e| peel_slice_elem(self, e))
                                                        .or_else(|| {
                                                            else_expr
                                                                .as_deref()
                                                                .and_then(|e| peel_slice_elem(self, e))
                                                        })
                                                }
                                                _ => peel_slice_elem(self, ie),
                                            }
                                        })
                                        .or_else(|| {
                                            // Seed partial tuple annotations like `(_, _, &dyn Fn(...))`
                                            // or `(fn(...) -> T, _)` on `match` / `if` expressions by
                                            // resolving concrete tuple slots and filling `_` slots from arms.
                                            let TypeExprKind::Tuple(pts) = &pt.kind else {
                                                return None;
                                            };
                                            let slice_ref_partial = |t: &TypeExpr| -> Option<bool> {
                                                if let TypeExprKind::Ref { mutable, inner } = &t.kind
                                                    && let TypeExprKind::Slice(elem) = &inner.kind
                                                    && type_expr_has_infer(elem)
                                                {
                                                    Some(*mutable)
                                                } else {
                                                    None
                                                }
                                            };
                                            let mut slots: Vec<Option<TypeId>> = pts
                                                .iter()
                                                .map(|t| {
                                                    (!type_expr_has_infer(t))
                                                        .then(|| {
                                                            self.sema
                                                                .resolve_type(
                                                                    t,
                                                                    self.mod_id,
                                                                    self.self_ty,
                                                                )
                                                                .ok()
                                                        })
                                                        .flatten()
                                                })
                                                .collect();
                                            if !slots.iter().any(Option::is_some)
                                                && !pts.iter().any(|t| {
                                                    slice_ref_partial(t).is_some()
                                                        || matches!(t.kind, TypeExprKind::FnPtr { .. })
                                                })
                                            {
                                                return None;
                                            }
                                            let fill_slot = |this: &mut Self,
                                                             pt_slot: &TypeExpr,
                                                             ej: &Expr|
                                             -> Option<TypeId> {
                                                if let TypeExprKind::FnPtr {
                                                    params: fp_params,
                                                    ret: fp_ret,
                                                    ..
                                                } = &pt_slot.kind
                                                    && let ExprKind::Closure {
                                                        params: cparams,
                                                        body: cbody,
                                                        ..
                                                    } = &ej.kind
                                                    && cparams.len() == fp_params.len()
                                                {
                                                    let cmark = this.hint_env.len();
                                                    let mut ptys: Vec<Option<TypeId>> =
                                                        Vec::with_capacity(cparams.len());
                                                    for (fp_p, cp) in
                                                        fp_params.iter().zip(cparams.iter())
                                                    {
                                                        let pty = (!type_expr_has_infer(fp_p))
                                                            .then(|| {
                                                                this.sema
                                                                    .resolve_type(
                                                                        fp_p,
                                                                        this.mod_id,
                                                                        this.self_ty,
                                                                    )
                                                                    .ok()
                                                            })
                                                            .flatten()
                                                            .or_else(|| {
                                                                cp.ty
                                                                    .as_ref()
                                                                    .filter(|t| {
                                                                        !type_expr_has_infer(t)
                                                                    })
                                                                    .and_then(|t| {
                                                                        this.sema
                                                                            .resolve_type(
                                                                                t,
                                                                                this.mod_id,
                                                                                this.self_ty,
                                                                            )
                                                                            .ok()
                                                                    })
                                                            });
                                                        if let Some(pt) = pty {
                                                            this.push_pat_hint_bindings(
                                                                &cp.pat, pt, "",
                                                            );
                                                        }
                                                        ptys.push(pty);
                                                    }
                                                    for (k, cp) in cparams.iter().enumerate() {
                                                        if ptys[k].is_none()
                                                            && let PatKind::Ident {
                                                                name: pname,
                                                                subpat: None,
                                                                ..
                                                            } = &cp.pat.kind
                                                            && let Some(inf_p) = this
                                                                .scan_expr_for_var_hint(
                                                                    pname, cbody,
                                                                )
                                                                .or_else(|| {
                                                                    if let ExprKind::Match {
                                                                        scrutinee,
                                                                        ..
                                                                    } = &cbody.kind
                                                                    {
                                                                        this.scan_expr_for_var_hint(
                                                                            pname, scrutinee,
                                                                        )
                                                                    } else {
                                                                        None
                                                                    }
                                                                })
                                                        {
                                                            this.push_pat_hint_bindings(
                                                                &cp.pat, inf_p, "",
                                                            );
                                                            ptys[k] = Some(inf_p);
                                                        }
                                                    }
                                                    let resolved_ret = fp_ret
                                                        .as_deref()
                                                        .filter(|t| !type_expr_has_infer(t))
                                                        .and_then(|t| {
                                                            this.sema
                                                                .resolve_type(
                                                                    t,
                                                                    this.mod_id,
                                                                    this.self_ty,
                                                                )
                                                                .ok()
                                                        })
                                                        .or_else(|| {
                                                            this.quick_infer_expr_ty(cbody)
                                                        })
                                                        .or_else(|| {
                                                            let mut cur = cbody.as_ref();
                                                            let mut bmark = None;
                                                            while let ExprKind::Block {
                                                                block: cb,
                                                                ..
                                                            } = &cur.kind
                                                            {
                                                                if bmark.is_none() {
                                                                    bmark =
                                                                        Some(this.hint_env.len());
                                                                }
                                                                for st in &cb.stmts {
                                                                    if let StmtKind::Let {
                                                                        pat,
                                                                        init: Some(li),
                                                                        ..
                                                                    } = &st.kind
                                                                        && let Some(lt) = this
                                                                            .quick_infer_expr_ty(li)
                                                                    {
                                                                        this.push_pat_hint_bindings(
                                                                            pat, lt, "",
                                                                        );
                                                                    }
                                                                }
                                                                if let Some(t) = cb.tail.as_deref()
                                                                {
                                                                    cur = t;
                                                                } else {
                                                                    break;
                                                                }
                                                            }
                                                            let res = if let ExprKind::Match {
                                                                scrutinee,
                                                                arms,
                                                            } = &cur.kind
                                                            {
                                                                let msty = this
                                                                    .quick_infer_expr_ty(scrutinee);
                                                                let mut egid_opt: Option<
                                                                    GenericTypeId,
                                                                > = None;
                                                                let mut inf_t = BTreeMap::new();
                                                                let mut inf_c = BTreeMap::new();
                                                                for arm in arms {
                                                                    let amark =
                                                                        this.hint_env.len();
                                                                    if let Some(st) = msty {
                                                                        this.push_pat_hint_bindings(
                                                                            &arm.pat, st, "",
                                                                        );
                                                                    }
                                                                    if let ExprKind::Call {
                                                                        callee,
                                                                        args,
                                                                    } = &arm.body.kind
                                                                        && let ExprKind::Path {
                                                                            segs,
                                                                            parent_ty_args,
                                                                            ty_args,
                                                                        } = &callee.kind
                                                                        && parent_ty_args.is_empty()
                                                                        && ty_args.is_empty()
                                                                        && let Some((egid, vidx)) =
                                                                            this.sema
                                                                                .resolve_generic_enum_variant_path(
                                                                                    segs,
                                                                                    this.mod_id,
                                                                                )
                                                                        && (egid_opt.is_none()
                                                                            || egid_opt
                                                                                == Some(egid))
                                                                    {
                                                                        egid_opt = Some(egid);
                                                                        let tpl = this
                                                                            .sema
                                                                            .generic_types
                                                                            [egid.0 as usize]
                                                                            .clone();
                                                                        if let crate::rust::sema::generics::GenericTypeKind::Enum(ed) = &tpl.kind
                                                                            && let Some(vd) = ed.variants.get(vidx)
                                                                            && let StructKind::Tuple(tfs) = &vd.kind
                                                                            && tfs.len() == args.len()
                                                                        {
                                                                            for (vf, a) in tfs.iter().zip(args.iter()) {
                                                                                let at_opt = this.quick_infer_expr_ty(a).or_else(|| {
                                                                                    let a_segs = match &a.kind {
                                                                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                                                                            if parent_ty_args.is_empty() && ty_args.is_empty() => Some(segs.as_slice()),
                                                                                        ExprKind::Call { callee, .. } => match &callee.kind {
                                                                                            ExprKind::Path { segs, parent_ty_args, ty_args }
                                                                                                if parent_ty_args.is_empty() && ty_args.is_empty() => Some(segs.as_slice()),
                                                                                            _ => None,
                                                                                        },
                                                                                        _ => None,
                                                                                    };
                                                                                    let (a_egid, _) = this.sema.resolve_generic_enum_variant_path(a_segs?, this.mod_id)?;
                                                                                    ptys.iter().flatten().copied().find(|&pt| {
                                                                                        this.sema.mono_type_origin.get(&pt).is_some_and(|(og, _)| *og == a_egid)
                                                                                    })
                                                                                });
                                                                                if let Some(at) = at_opt {
                                                                                    this.sema.unify_type_expr(
                                                                                        &vf.ty,
                                                                                        at,
                                                                                        &tpl.generics,
                                                                                        &mut inf_t,
                                                                                        &mut inf_c,
                                                                                        tpl.mod_id,
                                                                                        None,
                                                                                    );
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                    this.hint_env.truncate(amark);
                                                                }
                                                                egid_opt.and_then(|egid| {
                                                                    let gens = this
                                                                        .sema
                                                                        .generic_types
                                                                        [egid.0 as usize]
                                                                        .generics
                                                                        .clone();
                                                                    let mut margs =
                                                                        Vec::with_capacity(gens.len());
                                                                    for gp in &gens {
                                                                        match gp {
                                                                            GenericParam::Type {
                                                                                name: gn,
                                                                                ..
                                                                            } => {
                                                                                margs.push(
                                                                                    MonoArg::Type(
                                                                                        *inf_t
                                                                                            .get(gn)?,
                                                                                    ),
                                                                                );
                                                                            }
                                                                            GenericParam::Const {
                                                                                name: gn,
                                                                                ..
                                                                            } => {
                                                                                margs.push(
                                                                                    MonoArg::Const(
                                                                                        inf_c
                                                                                            .get(gn)?
                                                                                            .0,
                                                                                    ),
                                                                                );
                                                                            }
                                                                        }
                                                                    }
                                                                    this.sema
                                                                        .instantiate_generic_type_mono(
                                                                            egid,
                                                                            margs,
                                                                            cbody.span,
                                                                        )
                                                                        .ok()
                                                                })
                                                            } else {
                                                                None
                                                            };
                                                            if let Some(bm) = bmark {
                                                                this.hint_env.truncate(bm);
                                                            }
                                                            res
                                                        });
                                                    this.hint_env.truncate(cmark);
                                                    if ptys.iter().all(Option::is_some)
                                                        && let Some(ret_t) = resolved_ret
                                                    {
                                                        return Some(
                                                            this.sema.types.intern_fn_ptr(
                                                                FnPtrType {
                                                                    params: ptys
                                                                        .into_iter()
                                                                        .flatten()
                                                                        .collect(),
                                                                    ret: ret_t,
                                                                    is_c_abi: false,
                                                                    is_variadic: false,
                                                                },
                                                            ),
                                                        );
                                                    }
                                                }
                                                if let Some(rmut) = slice_ref_partial(pt_slot) {
                                                    let is_empty_arr = match &ej.kind {
                                                        ExprKind::Unary {
                                                            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                                            expr,
                                                        } => matches!(
                                                            &expr.kind,
                                                            ExprKind::Array(es) if es.is_empty()
                                                        ),
                                                        ExprKind::Array(es) => es.is_empty(),
                                                        _ => false,
                                                    };
                                                    if is_empty_arr {
                                                        return None;
                                                    }
                                                    let et = this.quick_infer_expr_ty(ej)?;
                                                    let inner =
                                                        this.sema.types.deref_inner(et).unwrap_or(et);
                                                    let elem = this.sema.vec_elem_ty(inner).or_else(
                                                        || match this.sema.types.get(inner) {
                                                            TypeKind::Slice(e) => Some(*e),
                                                            TypeKind::Array { elem: e, len }
                                                                if *len > 0 =>
                                                            {
                                                                Some(*e)
                                                            }
                                                            _ => None,
                                                        },
                                                    )?;
                                                    let sl = this.sema.types.intern_slice(elem);
                                                    return Some(
                                                        this.sema.types.intern_ref(rmut, sl),
                                                    );
                                                }
                                                this.quick_infer_expr_ty(ej)
                                            };
                                            match &ie.kind {
                                                ExprKind::Match { scrutinee, arms } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    for arm in arms {
                                                        let body_e = match &arm.body.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                match block.tail.as_deref() {
                                                                    Some(t) => t,
                                                                    None => continue,
                                                                }
                                                            }
                                                            _ => &arm.body,
                                                        };
                                                        let ExprKind::Tuple(es) = &body_e.kind
                                                        else {
                                                            continue;
                                                        };
                                                        if es.len() != slots.len() {
                                                            continue;
                                                        }
                                                        let mark = self.hint_env.len();
                                                        if let Some(st) = sty {
                                                            self.push_pat_hint_bindings(
                                                                &arm.pat, st, "",
                                                            );
                                                        }
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none()
                                                                && let Some(et) =
                                                                    fill_slot(self, &pts[j], ej)
                                                            {
                                                                slots[j] = Some(et);
                                                            }
                                                        }
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none() {
                                                                let segs_opt = match &ej.kind {
                                                                    ExprKind::Path {
                                                                        segs,
                                                                        parent_ty_args,
                                                                        ty_args,
                                                                    } if parent_ty_args.is_empty()
                                                                        && ty_args.is_empty() =>
                                                                    {
                                                                        Some(segs.as_slice())
                                                                    }
                                                                    ExprKind::Call { callee, .. } => {
                                                                        match &callee.kind {
                                                                            ExprKind::Path {
                                                                                segs,
                                                                                parent_ty_args,
                                                                                ty_args,
                                                                            } if parent_ty_args
                                                                                .is_empty()
                                                                                && ty_args
                                                                                    .is_empty() =>
                                                                            {
                                                                                Some(
                                                                                    segs.as_slice(),
                                                                                )
                                                                            }
                                                                            _ => None,
                                                                        }
                                                                    }
                                                                    _ => None,
                                                                };
                                                                if let Some(segs) = segs_opt
                                                                    && let Some((egid, _)) = self
                                                                        .sema
                                                                        .resolve_generic_enum_variant_path(
                                                                            segs,
                                                                            self.mod_id,
                                                                        )
                                                                {
                                                                    let matched = slots
                                                                        .iter()
                                                                        .flatten()
                                                                        .find_map(|&st| {
                                                                            if let TypeKind::FnPtr(fp) =
                                                                                self.sema.types.get(st)
                                                                            {
                                                                                fp.params
                                                                                    .first()
                                                                                    .copied()
                                                                                    .filter(|&p0| {
                                                                                        self.sema
                                                                                            .mono_type_origin
                                                                                            .get(&p0)
                                                                                            .is_some_and(
                                                                                                |(og, _)| {
                                                                                                    *og == egid
                                                                                                },
                                                                                            )
                                                                                    })
                                                                            } else {
                                                                                None
                                                                            }
                                                                        });
                                                                    if let Some(mt) = matched {
                                                                        slots[j] = Some(mt);
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        self.hint_env.truncate(mark);
                                                        if slots.iter().all(Option::is_some) {
                                                            break;
                                                        }
                                                    }
                                                }
                                                ExprKind::If {
                                                    then_blk,
                                                    else_expr,
                                                    ..
                                                } => {
                                                    let branches: [Option<(&[Stmt], &Expr)>; 2] = [
                                                        then_blk.tail.as_deref().map(|t| {
                                                            (then_blk.stmts.as_slice(), t)
                                                        }),
                                                        else_expr.as_deref().and_then(|ee| match &ee.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                block.tail.as_deref().map(|t| {
                                                                    (block.stmts.as_slice(), t)
                                                                })
                                                            }
                                                            _ => Some((&[][..], ee)),
                                                        }),
                                                    ];
                                                    for (bstmts, body_e) in
                                                        branches.into_iter().flatten()
                                                    {
                                                        let bmark = self.hint_env.len();
                                                        for st in bstmts {
                                                            if let StmtKind::Let {
                                                                pat,
                                                                ty,
                                                                init,
                                                                ..
                                                            } = &st.kind
                                                            {
                                                                let bty = ty
                                                                    .as_ref()
                                                                    .filter(|te| {
                                                                        !type_expr_has_infer(te)
                                                                    })
                                                                    .and_then(|te| {
                                                                        self.sema
                                                                            .resolve_type(
                                                                                te,
                                                                                self.mod_id,
                                                                                self.self_ty,
                                                                            )
                                                                            .ok()
                                                                    })
                                                                    .or_else(|| {
                                                                        init.as_ref().and_then(
                                                                            |ie| {
                                                                                self.quick_infer_expr_ty(
                                                                                    ie,
                                                                                )
                                                                            },
                                                                        )
                                                                    });
                                                                if let Some(bt) = bty {
                                                                    self.push_pat_hint_bindings(
                                                                        pat, bt, "",
                                                                    );
                                                                } else {
                                                                    self.push_pat_shadow_none(
                                                                        pat, "",
                                                                    );
                                                                }
                                                            }
                                                        }
                                                        if let ExprKind::Tuple(es) = &body_e.kind
                                                            && es.len() == slots.len()
                                                        {
                                                            for (j, ej) in es.iter().enumerate() {
                                                                if slots[j].is_none()
                                                                    && let Some(et) =
                                                                        fill_slot(self, &pts[j], ej)
                                                                {
                                                                    slots[j] = Some(et);
                                                                }
                                                            }
                                                        }
                                                        self.hint_env.truncate(bmark);
                                                    }
                                                }
                                                ExprKind::IfLet {
                                                    pat: ilpat,
                                                    scrutinee,
                                                    then_blk,
                                                    else_expr,
                                                } => {
                                                    let sty = self.quick_infer_expr_ty(scrutinee);
                                                    let mark = self.hint_env.len();
                                                    if let Some(st) = sty {
                                                        self.push_pat_hint_bindings(ilpat, st, "");
                                                    } else {
                                                        self.push_pat_shadow_none(ilpat, "");
                                                    }
                                                    for st in &then_blk.stmts {
                                                        if let StmtKind::Let {
                                                            pat,
                                                            ty,
                                                            init,
                                                            ..
                                                        } = &st.kind
                                                        {
                                                            let bty = ty
                                                                .as_ref()
                                                                .filter(|te| {
                                                                    !type_expr_has_infer(te)
                                                                })
                                                                .and_then(|te| {
                                                                    self.sema
                                                                        .resolve_type(
                                                                            te,
                                                                            self.mod_id,
                                                                            self.self_ty,
                                                                        )
                                                                        .ok()
                                                                })
                                                                .or_else(|| {
                                                                    init.as_ref().and_then(|ie| {
                                                                        self.quick_infer_expr_ty(ie)
                                                                    })
                                                                });
                                                            if let Some(bt) = bty {
                                                                self.push_pat_hint_bindings(
                                                                    pat, bt, "",
                                                                );
                                                            } else {
                                                                self.push_pat_shadow_none(pat, "");
                                                            }
                                                        }
                                                    }
                                                    if let Some(te) = then_blk.tail.as_deref()
                                                        && let ExprKind::Tuple(es) = &te.kind
                                                        && es.len() == slots.len()
                                                    {
                                                        for (j, ej) in es.iter().enumerate() {
                                                            if slots[j].is_none()
                                                                && let Some(et) =
                                                                    fill_slot(self, &pts[j], ej)
                                                            {
                                                                slots[j] = Some(et);
                                                            }
                                                        }
                                                    }
                                                    self.hint_env.truncate(mark);
                                                    if let Some(ee) = else_expr.as_deref() {
                                                        let emark = self.hint_env.len();
                                                        let body_e = match &ee.kind {
                                                            ExprKind::Block { block, .. } => {
                                                                for st in &block.stmts {
                                                                    if let StmtKind::Let {
                                                                        pat,
                                                                        ty,
                                                                        init,
                                                                        ..
                                                                    } = &st.kind
                                                                    {
                                                                        let bty = ty
                                                                            .as_ref()
                                                                            .filter(|te| {
                                                                                !type_expr_has_infer(
                                                                                    te,
                                                                                )
                                                                            })
                                                                            .and_then(|te| {
                                                                                self.sema
                                                                                    .resolve_type(
                                                                                        te,
                                                                                        self.mod_id,
                                                                                        self.self_ty,
                                                                                    )
                                                                                    .ok()
                                                                            })
                                                                            .or_else(|| {
                                                                                init.as_ref()
                                                                                    .and_then(|ie| {
                                                                                        self.quick_infer_expr_ty(ie)
                                                                                    })
                                                                            });
                                                                        if let Some(bt) = bty {
                                                                            self.push_pat_hint_bindings(pat, bt, "");
                                                                        } else {
                                                                            self.push_pat_shadow_none(pat, "");
                                                                        }
                                                                    }
                                                                }
                                                                block.tail.as_deref()
                                                            }
                                                            _ => Some(ee),
                                                        };
                                                        if let Some(Expr {
                                                            kind: ExprKind::Tuple(es),
                                                            ..
                                                        }) = body_e
                                                            && es.len() == slots.len()
                                                        {
                                                            for (j, ej) in es.iter().enumerate() {
                                                                if slots[j].is_none()
                                                                    && let Some(et) =
                                                                        fill_slot(self, &pts[j], ej)
                                                                {
                                                                    slots[j] = Some(et);
                                                                }
                                                            }
                                                        }
                                                        self.hint_env.truncate(emark);
                                                    }
                                                }
                                                _ => {}
                                            }
                                            if slots.iter().all(Option::is_some) {
                                                Some(self.sema.types.intern_tuple(
                                                    slots.into_iter().flatten().collect(),
                                                ))
                                            } else {
                                                None
                                            }
                                        })
                                        .or_else(|| {
                                            // Seed `let mut map: Map<_, (Set<_>, ...)> = Default::default();`
                                            // from `let (a, b, ...) = map.entry(k).or_default(); a.insert(v);`
                                            // including inside nested `for` loops.
                                            let PatKind::Ident {
                                                name: map_name,
                                                subpat: None,
                                                ..
                                            } = &pat.kind
                                            else {
                                                return None;
                                            };
                                            let TypeExprKind::Path {
                                                segs: map_segs,
                                                args: map_args,
                                            } = &pt.kind
                                            else {
                                                return None;
                                            };
                                            if map_args.len() != 2 {
                                                return None;
                                            }
                                            let (
                                                GenericArg::Type(k_te),
                                                GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Tuple(v_tes),
                                                    ..
                                                }),
                                            ) = (&map_args[0], &map_args[1])
                                            else {
                                                return None;
                                            };
                                            if !matches!(k_te.kind, TypeExprKind::Infer)
                                                || v_tes.is_empty()
                                            {
                                                return None;
                                            }
                                            let map_gid = self
                                                .sema
                                                .resolve_generic_type_path(map_segs, self.mod_id)?;
                                            let rem_stmts = &block.stmts[stmt_idx + 1..];
                                            fn scan_for_entry_tuple(
                                                this: &mut BodyChecker<'_>,
                                                map_name: &str,
                                                v_tes: &[TypeExpr],
                                                stmts: &[Stmt],
                                                tail: Option<&Expr>,
                                            ) -> Option<(TypeId, Vec<TypeId>)> {
                                                for (si, st) in stmts.iter().enumerate() {
                                                    match &st.kind {
                                                        StmtKind::Let {
                                                            pat: lpat,
                                                            init: Some(lie),
                                                            ..
                                                        } => {
                                                            if let PatKind::Tuple {
                                                                elems: telems,
                                                                ..
                                                            } = &lpat.kind
                                                                && telems.len() == v_tes.len()
                                                                && let ExprKind::MethodCall {
                                                                    receiver: entry_call,
                                                                    method: m_od,
                                                                    args: od_args,
                                                                    ..
                                                                } = &lie.kind
                                                                && m_od == "or_default"
                                                                && od_args.is_empty()
                                                                && let ExprKind::MethodCall {
                                                                    receiver: map_recv,
                                                                    method: m_en,
                                                                    args: en_args,
                                                                    ..
                                                                } = &entry_call.kind
                                                                && m_en == "entry"
                                                                && en_args.len() == 1
                                                                && is_var_path(map_recv, map_name)
                                                                && let Some(k_ty) = this
                                                                    .quick_infer_expr_ty(&en_args[0])
                                                            {
                                                                let rest = &stmts[si + 1..];
                                                                let mut v_tys =
                                                                    Vec::with_capacity(v_tes.len());
                                                                let mut all_ok = true;
                                                                for (subp, vte) in
                                                                    telems.iter().zip(v_tes.iter())
                                                                {
                                                                    let vt = if !type_expr_has_infer(
                                                                        vte,
                                                                    ) {
                                                                        this.sema
                                                                            .resolve_type(
                                                                                vte,
                                                                                this.mod_id,
                                                                                this.self_ty,
                                                                            )
                                                                            .ok()
                                                                    } else if let PatKind::Ident {
                                                                        name: sub_n,
                                                                        subpat: None,
                                                                        ..
                                                                    } = &subp.kind
                                                                        && let TypeExprKind::Path {
                                                                            segs: vs,
                                                                            args: va,
                                                                        } = &vte.kind
                                                                        && va.len() == 1
                                                                        && let Some(vgid) = this
                                                                            .sema
                                                                            .resolve_generic_type_path(
                                                                                vs,
                                                                                this.mod_id,
                                                                            )
                                                                    {
                                                                        let prev_tg =
                                                                            this.hint_target_gid;
                                                                        this.hint_target_gid =
                                                                            Some(vgid);
                                                                        let found = this
                                                                            .scan_stmts_for_var_hint(
                                                                                sub_n, rest, tail,
                                                                                None,
                                                                            );
                                                                        this.hint_target_gid =
                                                                            prev_tg;
                                                                        found
                                                                    } else {
                                                                        None
                                                                    };
                                                                    if let Some(vt) = vt {
                                                                        v_tys.push(vt);
                                                                    } else {
                                                                        all_ok = false;
                                                                        break;
                                                                    }
                                                                }
                                                                if all_ok {
                                                                    return Some((k_ty, v_tys));
                                                                }
                                                            }
                                                            if let Some(lt) =
                                                                this.quick_infer_expr_ty(lie)
                                                            {
                                                                this.push_pat_hint_bindings(
                                                                    lpat, lt, map_name,
                                                                );
                                                            }
                                                        }
                                                        StmtKind::Expr { expr: e, .. } => {
                                                            if let Some(r) =
                                                                scan_expr_for_entry_tuple(
                                                                    this, map_name, v_tes, e,
                                                                )
                                                            {
                                                                return Some(r);
                                                            }
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                                tail.and_then(|t| {
                                                    scan_expr_for_entry_tuple(
                                                        this, map_name, v_tes, t,
                                                    )
                                                })
                                            }
                                            fn scan_expr_for_entry_tuple(
                                                this: &mut BodyChecker<'_>,
                                                map_name: &str,
                                                v_tes: &[TypeExpr],
                                                e: &Expr,
                                            ) -> Option<(TypeId, Vec<TypeId>)> {
                                                match &e.kind {
                                                    ExprKind::For { pat, iter, body, .. } => {
                                                        let mark = this.hint_env.len();
                                                        if let Some(et) =
                                                            this.infer_for_iter_elem_ty(iter, true)
                                                        {
                                                            this.push_pat_hint_bindings(
                                                                pat, et, map_name,
                                                            );
                                                        }
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &body.stmts,
                                                            body.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r
                                                    }
                                                    ExprKind::Block { block, .. }
                                                    | ExprKind::Loop { body: block, .. }
                                                    | ExprKind::While { body: block, .. } => {
                                                        let mark = this.hint_env.len();
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &block.stmts,
                                                            block.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r
                                                    }
                                                    ExprKind::If {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    }
                                                    | ExprKind::IfLet {
                                                        then_blk,
                                                        else_expr,
                                                        ..
                                                    } => {
                                                        let mark = this.hint_env.len();
                                                        let r = scan_for_entry_tuple(
                                                            this,
                                                            map_name,
                                                            v_tes,
                                                            &then_blk.stmts,
                                                            then_blk.tail.as_deref(),
                                                        );
                                                        this.hint_env.truncate(mark);
                                                        r.or_else(|| {
                                                            else_expr.as_deref().and_then(|ee| {
                                                                scan_expr_for_entry_tuple(
                                                                    this, map_name, v_tes, ee,
                                                                )
                                                            })
                                                        })
                                                    }
                                                    _ => None,
                                                }
                                            }
                                            let mark = self.hint_env.len();
                                            let found_kv = scan_for_entry_tuple(
                                                self,
                                                map_name,
                                                v_tes,
                                                rem_stmts,
                                                block.tail.as_deref(),
                                            );
                                            self.hint_env.truncate(mark);
                                            let (k_ty, v_tys) = found_kv?;
                                            let v_tup = self.sema.types.intern_tuple(v_tys);
                                            let tpl_gens =
                                                self.sema.generic_types[map_gid.0 as usize]
                                                    .generics
                                                    .clone();
                                            let tpl_mod =
                                                self.sema.generic_types[map_gid.0 as usize].mod_id;
                                            let mut margs =
                                                vec![MonoArg::Type(k_ty), MonoArg::Type(v_tup)];
                                            for gp in tpl_gens.iter().skip(2) {
                                                if let GenericParam::Type {
                                                    default: Some(d), ..
                                                } = gp
                                                    && let Ok(dt) =
                                                        self.sema.resolve_type(d, tpl_mod, None)
                                                {
                                                    margs.push(MonoArg::Type(dt));
                                                }
                                            }
                                            self.sema
                                                .instantiate_generic_type_mono(
                                                    map_gid, margs, ie.span,
                                                )
                                                .ok()
                                        });
                                        let (peeled_ref, pt_eff, ie_eff) = match (
                                            &pt.kind, &ie.kind,
                                        ) {
                                            (
                                                TypeExprKind::Ref {
                                                    mutable: pm,
                                                    inner: pi,
                                                },
                                                ExprKind::Unary {
                                                    op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                                                    expr: ei,
                                                },
                                            ) => (Some((*pm, *op)), pi.as_ref(), ei.as_ref()),
                                            _ => (None, pt, ie),
                                        };
                                        let seed_eff = if peeled_ref.is_some() {
                                            seed.and_then(|t| self.sema.types.deref_inner(t))
                                        } else {
                                            seed
                                        };
                                        let e = if let ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                        } = &ie_eff.kind
                                            && method == "try_into"
                                            && ty_args.is_empty()
                                            && args.is_empty()
                                            && let TypeExprKind::Path {
                                                segs: pt_segs,
                                                args: pt_args,
                                            } = &pt_eff.kind
                                            && pt_segs.last().map(String::as_str) == Some("Result")
                                            && pt_args.len() == 2
                                            && let GenericArg::Type(ok_te) = &pt_args[0]
                                            && !type_expr_has_infer(ok_te)
                                            && let Ok(ok_ty) = self.sema.resolve_type(
                                                ok_te,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            && let Some(res_gid) = self.sema.core_result_gid()
                                            && let Ok(res_hint) =
                                                self.sema.instantiate_generic_type_mono(
                                                    res_gid,
                                                    vec![
                                                        MonoArg::Type(ok_ty),
                                                        MonoArg::Type(TY_UNIT),
                                                    ],
                                                    ie_eff.span,
                                                ) {
                                            self.check_method_call(
                                                receiver,
                                                method,
                                                ty_args,
                                                args,
                                                Some(res_hint),
                                                ie_eff.span,
                                            )?
                                        } else if let ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                        } = &ie_eff.kind
                                            && method == "collect"
                                            && ty_args.is_empty()
                                            && args.is_empty()
                                        {
                                            let hrecv = if let ExprKind::MethodCall {
                                                receiver: map_recv,
                                                method: map_m,
                                                ty_args: map_ty_args,
                                                args: map_args,
                                            } = &receiver.kind
                                                && map_m == "map"
                                                && map_ty_args.is_empty()
                                                && map_args.len() == 1
                                                && matches!(
                                                    map_args[0].kind,
                                                    ExprKind::Closure { .. }
                                                ) {
                                                let map_recv_hint = self
                                                    .infer_partial_collect_empty_array_hint(
                                                        pt_eff,
                                                        map_recv,
                                                        &map_args[0],
                                                    )
                                                    .or_else(|| {
                                                        let ExprKind::Range {
                                                            start: Some(lo),
                                                            end: Some(hi),
                                                            inclusive,
                                                        } = &map_recv.kind
                                                        else {
                                                            return None;
                                                        };
                                                        if !is_untyped_int_expr(lo)
                                                            || !is_untyped_int_expr(hi)
                                                        {
                                                            return None;
                                                        }
                                                        let ExprKind::Closure {
                                                            params: cparams,
                                                            body: cbody,
                                                            ..
                                                        } = &map_args[0].kind
                                                        else {
                                                            return None;
                                                        };
                                                        if cparams.len() != 1
                                                            || cparams[0].ty.is_some()
                                                        {
                                                            return None;
                                                        }
                                                        let PatKind::Ident {
                                                            name: pname,
                                                            subpat: None,
                                                            ..
                                                        } = &cparams[0].pat.kind
                                                        else {
                                                            return None;
                                                        };
                                                        let raw_et = self
                                                            .scan_expr_for_var_hint(pname, cbody)?;
                                                        let et = self
                                                            .sema
                                                            .types
                                                            .deref_inner(raw_et)
                                                            .unwrap_or(raw_et);
                                                        if !self.sema.types.is_int(et) {
                                                            return None;
                                                        }
                                                        let core_mod = self.sema.core_mod_id?;
                                                        let &ops_mod = self.sema.modules[core_mod]
                                                            .submodules
                                                            .get("ops")?;
                                                        let &rgid = self.sema.modules[ops_mod]
                                                            .generic_types
                                                            .get(if *inclusive {
                                                                "RangeInclusive"
                                                            } else {
                                                                "Range"
                                                            })?;
                                                        self.sema
                                                            .instantiate_generic_type_mono(
                                                                rgid,
                                                                vec![MonoArg::Type(et)],
                                                                map_recv.span,
                                                            )
                                                            .ok()
                                                    });
                                                let h_inner =
                                                    self.check_expr(map_recv, map_recv_hint)?;
                                                let inner_item = self
                                                    .sema
                                                    .core_trait_id("iter", "Iterator")
                                                    .and_then(|tid| {
                                                        self.sema.resolve_assoc_type(
                                                            h_inner.ty,
                                                            Some(tid),
                                                            "Item",
                                                        )
                                                    });
                                                let prev_cs = self.expected_closure_sig.clone();
                                                let prev_cpr =
                                                    self.expected_closure_partial_ret.clone();
                                                if let Some(ii) = inner_item
                                                    && let Some(ret_h) = self
                                                        .infer_partial_collect_map_ret_hint(
                                                            pt_eff,
                                                            ii,
                                                            &map_args[0],
                                                        )
                                                        .or_else(|| {
                                                            let is_res_partial = matches!(
                                                                &pt_eff.kind,
                                                                TypeExprKind::Path { segs, .. }
                                                                    if segs.last().map(String::as_str) == Some("Result")
                                                            );
                                                            (!is_res_partial)
                                                                .then_some(seed_eff)
                                                                .flatten()
                                                                .and_then(|se| {
                                                                    self.infer_collect_elem_ty(
                                                                        receiver,
                                                                        &[],
                                                                        Some(se),
                                                                    )
                                                                })
                                                                .filter(|&se_elem| {
                                                                    let se_inner = self
                                                                        .sema
                                                                        .box_inner_ty(se_elem)
                                                                        .or_else(|| {
                                                                            self.sema
                                                                                .rc_inner_ty(se_elem)
                                                                        })
                                                                        .or_else(|| {
                                                                            self.sema
                                                                                .types
                                                                                .deref_inner(se_elem)
                                                                        })
                                                                        .unwrap_or(se_elem);
                                                                    if matches!(
                                                                        self.sema
                                                                            .types
                                                                            .get(se_inner),
                                                                        TypeKind::DynTrait(_)
                                                                    ) {
                                                                        return true;
                                                                    }
                                                                    if let ExprKind::Closure {
                                                                        params: cp,
                                                                        body: cb,
                                                                        ..
                                                                    } = &map_args[0].kind
                                                                        && cp.len() == 1
                                                                    {
                                                                        let mark =
                                                                            self.hint_env.len();
                                                                        self.push_pat_hint_bindings(
                                                                            &cp[0].pat, ii, "",
                                                                        );
                                                                        let bty = self
                                                                            .quick_infer_expr_ty(
                                                                                cb,
                                                                            );
                                                                        self.hint_env
                                                                            .truncate(mark);
                                                                        if let Some(bt) = bty {
                                                                            let bt_inner = self
                                                                                .sema
                                                                                .box_inner_ty(bt)
                                                                                .or_else(|| {
                                                                                    self.sema
                                                                                        .rc_inner_ty(
                                                                                            bt,
                                                                                        )
                                                                                })
                                                                                .or_else(|| {
                                                                                    self.sema
                                                                                        .types
                                                                                        .deref_inner(
                                                                                            bt,
                                                                                        )
                                                                                })
                                                                                .unwrap_or(bt);
                                                                            if matches!(
                                                                                self.sema
                                                                                    .types
                                                                                    .get(bt_inner),
                                                                                TypeKind::DynTrait(
                                                                                    _
                                                                                )
                                                                            ) {
                                                                                return false;
                                                                            }
                                                                        }
                                                                    }
                                                                    true
                                                                })
                                                        })
                                                {
                                                    self.expected_closure_sig =
                                                        Some((vec![ii], Some(ret_h)));
                                                } else if let TypeExprKind::Path {
                                                    segs: pt_segs,
                                                    args: pt_args,
                                                } = &pt_eff.kind
                                                    && pt_args.len() == 2
                                                    && let (
                                                        GenericArg::Type(k_te),
                                                        GenericArg::Type(v_te),
                                                    ) = (&pt_args[0], &pt_args[1])
                                                    && (!matches!(k_te.kind, TypeExprKind::Infer)
                                                        || !matches!(
                                                            v_te.kind,
                                                            TypeExprKind::Infer
                                                        ))
                                                    && self
                                                        .sema
                                                        .resolve_generic_type_path(
                                                            pt_segs,
                                                            self.mod_id,
                                                        )
                                                        .map(|g| self.unwrap_generic_type_alias(g))
                                                        .is_some_and(|ug| {
                                                            Some(ug) != self.sema.core_result_gid()
                                                                && Some(ug)
                                                                    != self.sema.core_option_gid()
                                                        })
                                                {
                                                    let pair_te = TypeExpr {
                                                        kind: TypeExprKind::Tuple(vec![
                                                            k_te.clone(),
                                                            v_te.clone(),
                                                        ]),
                                                        span: pt_eff.span,
                                                    };
                                                    self.expected_closure_partial_ret =
                                                        Some((self.mod_id, pair_te, None));
                                                }
                                                let mapped = self.check_method_call_on_hir(
                                                    h_inner,
                                                    map_recv.span,
                                                    map_m,
                                                    map_ty_args,
                                                    map_args,
                                                    None,
                                                    receiver.span,
                                                    0,
                                                );
                                                self.expected_closure_sig = prev_cs;
                                                self.expected_closure_partial_ret = prev_cpr;
                                                mapped?
                                            } else if !matches!(
                                                &pt_eff.kind,
                                                TypeExprKind::Path { segs, .. }
                                                    if matches!(
                                                        segs.last().map(String::as_str),
                                                        Some("Result" | "Option")
                                                    )
                                            ) && let Some(ih) = seed_eff
                                                .and_then(|se| {
                                                    self.extract_collect_item_ty(se, receiver.span)
                                                })
                                                .or(iter_item_hint)
                                            {
                                                match self
                                                    .check_iter_expr_with_item_hint(receiver, ih)
                                                {
                                                    Ok(v) => v,
                                                    Err(err)
                                                        if err
                                                            .message
                                                            .starts_with("mismatched types") =>
                                                    {
                                                        match self.check_expr(receiver, None) {
                                                            Ok(v) => v,
                                                            Err(_) => return Err(err),
                                                        }
                                                    }
                                                    Err(err) => return Err(err),
                                                }
                                            } else {
                                                self.check_expr(receiver, None)?
                                            };
                                            let collect_seed = if seed_eff.is_some()
                                                && let Some(se) = seed_eff
                                                && let Some(se_elem) = self.sema.vec_elem_ty(se)
                                                && let Some(it_tid) =
                                                    self.sema.core_trait_id("iter", "Iterator")
                                                && let Some(item_ty) = self.sema.resolve_assoc_type(
                                                    hrecv.ty,
                                                    Some(it_tid),
                                                    "Item",
                                                )
                                                && item_ty != se_elem
                                                && {
                                                    let item_inner = self
                                                        .sema
                                                        .box_inner_ty(item_ty)
                                                        .or_else(|| self.sema.rc_inner_ty(item_ty))
                                                        .or_else(|| {
                                                            self.sema.types.deref_inner(item_ty)
                                                        })
                                                        .unwrap_or(item_ty);
                                                    let se_inner = self
                                                        .sema
                                                        .box_inner_ty(se_elem)
                                                        .or_else(|| self.sema.rc_inner_ty(se_elem))
                                                        .or_else(|| {
                                                            self.sema.types.deref_inner(se_elem)
                                                        })
                                                        .unwrap_or(se_elem);
                                                    matches!(
                                                        self.sema.types.get(item_inner),
                                                        TypeKind::DynTrait(_)
                                                    ) && !matches!(
                                                        self.sema.types.get(se_inner),
                                                        TypeKind::DynTrait(_)
                                                    )
                                                } {
                                                None
                                            } else if seed_eff.is_some()
                                                && let TypeExprKind::Path {
                                                    segs: pt_segs,
                                                    args: pt_args,
                                                } = &pt_eff.kind
                                                && pt_segs.last().map(String::as_str)
                                                    == Some("Result")
                                                && pt_args.len() == 2
                                                && matches!(
                                                    &pt_args[1],
                                                    GenericArg::Type(err_te) if type_expr_has_infer(err_te)
                                                )
                                                && let Some(it_tid) =
                                                    self.sema.core_trait_id("iter", "Iterator")
                                                && let Some(item_ty) = self.sema.resolve_assoc_type(
                                                    hrecv.ty,
                                                    Some(it_tid),
                                                    "Item",
                                                )
                                                && let TypeKind::Enum(item_et) =
                                                    self.sema.types.get(item_ty)
                                                && item_et
                                                    .variants
                                                    .iter()
                                                    .any(|v| v.name == "Err" && v.fields.len() == 1)
                                            {
                                                None
                                            } else {
                                                seed_eff
                                            };
                                            let mut sv_collect_seed = collect_seed;
                                            let mut use_synthetic_targs = true;
                                            if sv_collect_seed.is_none()
                                                && let TypeExprKind::Path {
                                                    segs: sv_segs,
                                                    args: sv_args,
                                                } = &pt_eff.kind
                                                && sv_args.len() == 1
                                                && let GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Array(elem_te, len_expr),
                                                    ..
                                                }) = &sv_args[0]
                                                && matches!(elem_te.kind, TypeExprKind::Infer)
                                                && let Some(sv_gid) = self
                                                    .sema
                                                    .resolve_generic_type_path(sv_segs, self.mod_id)
                                                && let Some(it_tid) =
                                                    self.sema.core_trait_id("iter", "Iterator")
                                                && let Some(item_ty) = self.sema.resolve_assoc_type(
                                                    hrecv.ty,
                                                    Some(it_tid),
                                                    "Item",
                                                )
                                                && !self.sema.types.is_unsized(item_ty)
                                                && let Ok((cv, _)) = self.sema.eval_const_expr(
                                                    len_expr,
                                                    Some(TY_USIZE),
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                && let Some(n) = cv.as_i128().filter(|&v| v >= 0)
                                                && let arr_ty =
                                                    self.sema.types.intern_array(item_ty, n as u64)
                                                && let Ok(sv_ty) =
                                                    self.sema.instantiate_generic_type_mono(
                                                        sv_gid,
                                                        vec![MonoArg::Type(arr_ty)],
                                                        ie_eff.span,
                                                    )
                                            {
                                                sv_collect_seed = Some(sv_ty);
                                                use_synthetic_targs = false;
                                            }
                                            let synthetic_targs = if use_synthetic_targs {
                                                vec![GenericArg::Type(pt_eff.clone())]
                                            } else {
                                                Vec::new()
                                            };
                                            let col = self.check_method_call_on_hir(
                                                hrecv,
                                                receiver.span,
                                                method,
                                                &synthetic_targs,
                                                args,
                                                sv_collect_seed,
                                                ie_eff.span,
                                                0,
                                            )?;
                                            if let Some((pm, op)) = peeled_ref {
                                                let rty = self.sema.types.intern_ref(pm, col.ty);
                                                HirExpr {
                                                    kind: HirExprKind::Unary {
                                                        op,
                                                        expr: Box::new(col),
                                                    },
                                                    ty: rty,
                                                    span: ie.span,
                                                }
                                            } else {
                                                col
                                            }
                                        } else if let ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                        } = &ie_eff.kind
                                            && method == "into"
                                            && ty_args.is_empty()
                                            && args.is_empty()
                                        {
                                            let hrecv = self.check_expr(receiver, None)?;
                                            let into_exp = seed_eff.or_else(|| {
                                                self.infer_partial_into_target_ty(pt_eff, hrecv.ty)
                                            });
                                            let converted = self.check_method_call_on_hir(
                                                hrecv,
                                                receiver.span,
                                                method,
                                                ty_args,
                                                args,
                                                into_exp,
                                                ie_eff.span,
                                                0,
                                            )?;
                                            if let Some((pm, op)) = peeled_ref {
                                                let rty =
                                                    self.sema.types.intern_ref(pm, converted.ty);
                                                HirExpr {
                                                    kind: HirExprKind::Unary {
                                                        op,
                                                        expr: Box::new(converted),
                                                    },
                                                    ty: rty,
                                                    span: ie.span,
                                                }
                                            } else {
                                                converted
                                            }
                                        } else if let ExprKind::MethodCall {
                                            receiver,
                                            method,
                                            ty_args,
                                            args,
                                        } = &ie_eff.kind
                                            && matches!(method.as_str(), "partition" | "unzip")
                                            && ty_args.is_empty()
                                            && let TypeExprKind::Tuple(pts) = &pt_eff.kind
                                            && pts.len() == 2
                                        {
                                            let hrecv = if method == "unzip"
                                                && let Some(se) = seed_eff
                                                && let TypeKind::Tuple(ts) =
                                                    self.sema.types.get(se).clone()
                                                && ts.elems.len() == 2
                                                && let (Some(a), Some(b)) = (
                                                    self.infer_collect_elem_ty(
                                                        receiver,
                                                        &[],
                                                        Some(ts.elems[0]),
                                                    ),
                                                    self.infer_collect_elem_ty(
                                                        receiver,
                                                        &[],
                                                        Some(ts.elems[1]),
                                                    ),
                                                ) {
                                                let pair_ty =
                                                    self.sema.types.intern_tuple(vec![a, b]);
                                                self.check_iter_expr_with_item_hint(
                                                    receiver, pair_ty,
                                                )?
                                            } else {
                                                self.check_expr(receiver, None)?
                                            };
                                            let item_ty = self
                                                .sema
                                                .core_trait_id("iter", "Iterator")
                                                .and_then(|tid| {
                                                    self.sema.resolve_assoc_type(
                                                        hrecv.ty,
                                                        Some(tid),
                                                        "Item",
                                                    )
                                                });
                                            let resolve_part_container =
                                            |this: &mut Self, te: &TypeExpr, elem: TypeId| -> Option<TypeId> {
                                                if !type_expr_has_infer(te) {
                                                    return this
                                                        .sema
                                                        .resolve_type(te, this.mod_id, this.self_ty)
                                                        .ok();
                                                }
                                                let TypeExprKind::Path { segs, args: pargs } = &te.kind else {
                                                    return None;
                                                };
                                                if pargs.len() == 1
                                                    && matches!(
                                                        pargs[0],
                                                        GenericArg::Type(TypeExpr {
                                                            kind: TypeExprKind::Infer,
                                                            ..
                                                        })
                                                    )
                                                    && let Some(gid) = this
                                                        .sema
                                                        .resolve_generic_type_path(segs, this.mod_id)
                                                {
                                                    this.sema
                                                        .instantiate_generic_type_mono(
                                                            gid,
                                                            vec![MonoArg::Type(elem)],
                                                            ie_eff.span,
                                                        )
                                                        .ok()
                                                } else if pargs.len() == 2
                                                    && let TypeKind::Tuple(tt) =
                                                        this.sema.types.get(elem).clone()
                                                    && tt.elems.len() == 2
                                                    && let Some(gid) = this
                                                        .sema
                                                        .resolve_generic_type_path(segs, this.mod_id)
                                                {
                                                    let mut margs = Vec::with_capacity(2);
                                                    for (i, ga) in pargs.iter().enumerate() {
                                                        match ga {
                                                            GenericArg::Type(TypeExpr {
                                                                kind: TypeExprKind::Infer,
                                                                ..
                                                            }) => margs.push(MonoArg::Type(tt.elems[i])),
                                                            GenericArg::Type(arg_te)
                                                                if !type_expr_has_infer(arg_te) =>
                                                            {
                                                                let resolved = this
                                                                    .sema
                                                                    .resolve_type(
                                                                        arg_te,
                                                                        this.mod_id,
                                                                        this.self_ty,
                                                                    )
                                                                    .ok()?;
                                                                margs.push(MonoArg::Type(resolved));
                                                            }
                                                            _ => return None,
                                                        }
                                                    }
                                                    let tpl_gens = this.sema.generic_types
                                                        [gid.0 as usize]
                                                        .generics
                                                        .clone();
                                                    let tpl_mod =
                                                        this.sema.generic_types[gid.0 as usize].mod_id;
                                                    for gp in tpl_gens.iter().skip(margs.len()) {
                                                        if let GenericParam::Type {
                                                            default: Some(def_te),
                                                            ..
                                                        } = gp
                                                            && let Ok(dt) = this
                                                                .sema
                                                                .resolve_type(def_te, tpl_mod, None)
                                                        {
                                                            margs.push(MonoArg::Type(dt));
                                                        }
                                                    }
                                                    this.sema
                                                        .instantiate_generic_type_mono(
                                                            gid,
                                                            margs,
                                                            ie_eff.span,
                                                        )
                                                        .ok()
                                                } else {
                                                    None
                                                }
                                            };
                                            let part_exp = if method == "partition"
                                                && let Some(it) = item_ty
                                                && let Some(c0) =
                                                    resolve_part_container(self, &pts[0], it)
                                            {
                                                Some(self.sema.types.intern_tuple(vec![c0, c0]))
                                            } else if method == "unzip"
                                                && let Some(it) = item_ty
                                                && let TypeKind::Tuple(tt) =
                                                    self.sema.types.get(it).clone()
                                                && tt.elems.len() == 2
                                                && let Some(c0) = resolve_part_container(
                                                    self,
                                                    &pts[0],
                                                    tt.elems[0],
                                                )
                                                && let Some(c1) = resolve_part_container(
                                                    self,
                                                    &pts[1],
                                                    tt.elems[1],
                                                )
                                            {
                                                Some(self.sema.types.intern_tuple(vec![c0, c1]))
                                            } else {
                                                seed_eff
                                            };
                                            self.check_method_call_on_hir(
                                                hrecv,
                                                receiver.span,
                                                method,
                                                ty_args,
                                                args,
                                                part_exp,
                                                ie_eff.span,
                                                0,
                                            )?
                                        } else if seed.is_none()
                                            && !matches!(ie.kind, ExprKind::Block { .. })
                                            && let Some(ih) = iter_item_hint
                                        {
                                            match self.check_iter_expr_with_item_hint(ie, ih) {
                                                Ok(v) => v,
                                                Err(err)
                                                    if err
                                                        .message
                                                        .starts_with("mismatched types") =>
                                                {
                                                    match self.check_expr(ie, None) {
                                                        Ok(v) => v,
                                                        Err(_) => return Err(err),
                                                    }
                                                }
                                                Err(err) => return Err(err),
                                            }
                                        } else {
                                            let prev_ep = self.expected_partial_ty.take();
                                            let prev_te = self.try_err_hint;
                                            let mut merged_seed = seed.and_then(|s| {
                                                self.resolve_partial_type_expr(pt, s).ok()
                                            });
                                            let mut exact_sv_collect: Option<(GenericTypeId, u64)> =
                                                None;
                                            if merged_seed.is_none()
                                                && let TypeExprKind::Path {
                                                    segs: psegs,
                                                    args: pargs,
                                                } = &pt.kind
                                                && pargs.len() == 1
                                                && let GenericArg::Type(TypeExpr {
                                                    kind: TypeExprKind::Array(elem_te, len_expr),
                                                    ..
                                                }) = &pargs[0]
                                                && matches!(elem_te.kind, TypeExprKind::Infer)
                                                && let Some(gid) = self
                                                    .sema
                                                    .resolve_generic_type_path(psegs, self.mod_id)
                                            {
                                                fn find_push_arg(e: &Expr) -> Option<&Expr> {
                                                    match &e.kind {
                                                        ExprKind::Block { block, .. } => {
                                                            for st in &block.stmts {
                                                                if let StmtKind::Expr {
                                                                    expr, ..
                                                                } = &st.kind
                                                                    && let Some(a) =
                                                                        find_push_arg(expr)
                                                                {
                                                                    return Some(a);
                                                                }
                                                            }
                                                            block
                                                                .tail
                                                                .as_deref()
                                                                .and_then(find_push_arg)
                                                        }
                                                        ExprKind::If {
                                                            then_blk,
                                                            else_expr,
                                                            ..
                                                        } => then_blk
                                                            .stmts
                                                            .iter()
                                                            .find_map(|st| match &st.kind {
                                                                StmtKind::Expr { expr, .. } => {
                                                                    find_push_arg(expr)
                                                                }
                                                                _ => None,
                                                            })
                                                            .or_else(|| {
                                                                then_blk
                                                                    .tail
                                                                    .as_deref()
                                                                    .and_then(find_push_arg)
                                                            })
                                                            .or_else(|| {
                                                                else_expr
                                                                    .as_deref()
                                                                    .and_then(find_push_arg)
                                                            }),
                                                        ExprKind::MethodCall {
                                                            method,
                                                            args,
                                                            ..
                                                        } if method == "push"
                                                            && args.len() == 1 =>
                                                        {
                                                            Some(&args[0])
                                                        }
                                                        _ => None,
                                                    }
                                                }
                                                let sv_elem_ty = find_push_arg(ie)
                                                    .and_then(|pa| self.quick_infer_expr_ty(pa))
                                                    .or_else(|| {
                                                        if let ExprKind::MethodCall {
                                                            receiver,
                                                            method,
                                                            args,
                                                            ..
                                                        } = &ie.kind
                                                            && method == "collect"
                                                            && args.is_empty()
                                                        {
                                                            self.infer_for_iter_elem_ty(
                                                                receiver, false,
                                                            )
                                                        } else {
                                                            None
                                                        }
                                                    });
                                                if let Ok((cv, _)) = self.sema.eval_const_expr(
                                                    len_expr,
                                                    Some(TY_USIZE),
                                                    self.mod_id,
                                                    self.self_ty,
                                                ) && let Some(n) =
                                                    cv.as_i128().filter(|&v| v >= 0)
                                                {
                                                    if let Some(elem_ty) = sv_elem_ty {
                                                        let arr_ty = self
                                                            .sema
                                                            .types
                                                            .intern_array(elem_ty, n as u64);
                                                        merged_seed = self
                                                            .sema
                                                            .instantiate_generic_type_mono(
                                                                gid,
                                                                vec![MonoArg::Type(arr_ty)],
                                                                ie.span,
                                                            )
                                                            .ok();
                                                    } else if let ExprKind::MethodCall {
                                                        method,
                                                        ty_args,
                                                        args,
                                                        ..
                                                    } = &ie.kind
                                                        && method == "collect"
                                                        && ty_args.is_empty()
                                                        && args.is_empty()
                                                    {
                                                        exact_sv_collect = Some((gid, n as u64));
                                                    }
                                                }
                                            }
                                            if let Some((sv_gid, sv_n)) = exact_sv_collect
                                                && let ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    ty_args,
                                                    args,
                                                } = &ie.kind
                                            {
                                                let r = (|| -> Result<HirExpr, RustError> {
                                                    let hrecv = self.check_expr(receiver, None)?;
                                                    let col_exp = self
                                                        .sema
                                                        .core_trait_id("iter", "Iterator")
                                                        .and_then(|tid| {
                                                            self.sema.resolve_assoc_type(
                                                                hrecv.ty,
                                                                Some(tid),
                                                                "Item",
                                                            )
                                                        })
                                                        .filter(|&it| {
                                                            !self.sema.types.is_unsized(it)
                                                        })
                                                        .and_then(|it| {
                                                            let arr_ty = self
                                                                .sema
                                                                .types
                                                                .intern_array(it, sv_n);
                                                            self.sema
                                                                .instantiate_generic_type_mono(
                                                                    sv_gid,
                                                                    vec![MonoArg::Type(arr_ty)],
                                                                    ie.span,
                                                                )
                                                                .ok()
                                                        });
                                                    self.check_method_call_on_hir(
                                                        hrecv,
                                                        receiver.span,
                                                        method,
                                                        ty_args,
                                                        args,
                                                        col_exp,
                                                        ie.span,
                                                        0,
                                                    )
                                                })(
                                                );
                                                self.try_err_hint = prev_te;
                                                self.expected_partial_ty = prev_ep;
                                                r?
                                            } else {
                                                if merged_seed.is_none() {
                                                    self.expected_partial_ty =
                                                        Some((self.mod_id, pt.clone(), None));
                                                    let (pt_mod, exp_pt) = self
                                                        .expand_type_alias_for_unify(
                                                            self.mod_id,
                                                            pt.clone(),
                                                        );
                                                    if let TypeExprKind::Path {
                                                        segs: psegs,
                                                        args: pargs,
                                                    } = &exp_pt.kind
                                                        && pargs.len() == 2
                                                        && let GenericArg::Type(err_te) = &pargs[1]
                                                        && !type_expr_has_infer(err_te)
                                                        && self
                                                            .sema
                                                            .resolve_generic_type_path(
                                                                psegs, pt_mod,
                                                            )
                                                            .map(|g| {
                                                                self.unwrap_generic_type_alias(g)
                                                            })
                                                            == self.sema.core_result_gid()
                                                        && let Ok(err_ty) = self.sema.resolve_type(
                                                            err_te,
                                                            pt_mod,
                                                            self.self_ty,
                                                        )
                                                    {
                                                        self.try_err_hint = Some(err_ty);
                                                    }
                                                }
                                                let r = self.check_expr(ie, merged_seed);
                                                self.try_err_hint = prev_te;
                                                self.expected_partial_ty = prev_ep;
                                                r?
                                            }
                                        };
                                        let resolved = self.resolve_partial_type_expr(pt, e.ty)?;
                                        ann_ty = Some(resolved);
                                        self.coerce_expr(e, resolved)
                                    } else {
                                        let e = if ann_ty.is_none()
                                            && hint_ty.is_none()
                                            && let Some(ih) = iter_item_hint
                                        {
                                            match self.check_iter_expr_with_item_hint(ie, ih) {
                                                Ok(v) => v,
                                                Err(err)
                                                    if err
                                                        .message
                                                        .starts_with("mismatched types") =>
                                                {
                                                    match self.check_expr(ie, None) {
                                                        Ok(v) => v,
                                                        Err(_) => return Err(err),
                                                    }
                                                }
                                                Err(err) => return Err(err),
                                            }
                                        } else if ann_ty.is_none()
                                            && hint_ty.is_none()
                                            && let PatKind::Ident {
                                                name, subpat: None, ..
                                            } = &pat.kind
                                            && let ExprKind::MethodCall {
                                                method,
                                                ty_args,
                                                args,
                                                ..
                                            } = &ie.kind
                                            && method == "collect"
                                            && ty_args.is_empty()
                                            && args.is_empty()
                                            && let Some((ep_mod, ep_te, ep_sub)) =
                                                self.expected_partial_ty.clone()
                                            && let TypeExprKind::Tuple(pts) = &ep_te.kind
                                            && let Some(Expr {
                                                kind: ExprKind::Tuple(tes),
                                                ..
                                            }) = block.tail.as_deref()
                                            && pts.len() == tes.len()
                                            && let Some(slot_idx) =
                                                tes.iter().position(|te| is_var_path(te, name))
                                            && !matches!(pts[slot_idx].kind, TypeExprKind::Infer)
                                        {
                                            let prev_ep = self.expected_partial_ty.replace((
                                                ep_mod,
                                                pts[slot_idx].clone(),
                                                ep_sub,
                                            ));
                                            let r = self.check_expr(ie, None);
                                            self.expected_partial_ty = prev_ep;
                                            r?
                                        } else if ann_ty.is_none()
                                            && hint_ty.is_none()
                                            && let PatKind::Ident {
                                                name, subpat: None, ..
                                            } = &pat.kind
                                            && block
                                                .tail
                                                .as_deref()
                                                .is_some_and(|t| is_var_path(t, name))
                                            && let Some(ep) =
                                                self.expected_partial_ty.clone().or_else(|| {
                                                    (self.scopes.len() <= 2)
                                                        .then(|| self.partial_rpit_ret.clone())
                                                        .flatten()
                                                })
                                        {
                                            let prev_ep = self.expected_partial_ty.replace(ep);
                                            let r = self.check_expr(ie, None);
                                            self.expected_partial_ty = prev_ep;
                                            r?
                                        } else if ann_ty.is_none()
                                            && hint_ty.is_none()
                                            && let PatKind::Ident {
                                                name, subpat: None, ..
                                            } = &pat.kind
                                            && let ExprKind::MethodCall {
                                                receiver,
                                                method,
                                                ty_args,
                                                args,
                                            } = &ie.kind
                                            && method == "collect"
                                            && ty_args.is_empty()
                                            && args.is_empty()
                                            && let Some(cgid) = self
                                                .infer_collect_container_gid_from_uses(
                                                    name,
                                                    &block.stmts[stmt_idx + 1..],
                                                    block.tail.as_deref(),
                                                )
                                        {
                                            let hrecv = self.check_expr(receiver, None)?;
                                            let item_ty = self
                                                .sema
                                                .core_trait_id("iter", "Iterator")
                                                .and_then(|tid| {
                                                    self.sema.resolve_assoc_type(
                                                        hrecv.ty,
                                                        Some(tid),
                                                        "Item",
                                                    )
                                                });
                                            let col_exp = item_ty.and_then(|it| {
                                                self.instantiate_collect_container(
                                                    cgid, it, ie.span,
                                                )
                                            });
                                            self.check_method_call_on_hir(
                                                hrecv,
                                                receiver.span,
                                                method,
                                                ty_args,
                                                args,
                                                col_exp,
                                                ie.span,
                                                0,
                                            )?
                                        } else if ann_ty.is_none() && hint_ty.is_some() {
                                            match self.check_expr(ie, hint_ty) {
                                                Ok(v) => v,
                                                Err(err)
                                                    if err
                                                        .message
                                                        .starts_with("mismatched types") =>
                                                {
                                                    match self.check_expr(ie, None) {
                                                        Ok(v) => v,
                                                        Err(_) => return Err(err),
                                                    }
                                                }
                                                Err(err) => return Err(err),
                                            }
                                        } else {
                                            self.check_expr(ie, ann_ty.or(hint_ty))?
                                        };
                                        if let Some(at) = ann_ty {
                                            self.coerce_expr(e, at)
                                        } else {
                                            Ok(e)
                                        }
                                    }
                                })();
                                self.expected_closure_sig = prev_csig;
                                if set_prov_try {
                                    self.provisional_try_ret = prev_prov_try;
                                    self.provisional_result_ok = prev_prov_ok;
                                    self.provisional_result_err = prev_prov_err;
                                    self.arg_future_output = prev_arg_rfo_let;
                                    self.layer_subscriber_hint = prev_layer_sub;
                                    self.try_err_hint = prev_try_err_let;
                                }
                                let checked = check_res?;
                                let checked = if ann_ty.is_none() {
                                    self.maybe_deref_slice_scrutinee(ie, checked)
                                } else {
                                    checked
                                };
                                Some(checked)
                            }
                            None => {
                                self.expected_closure_sig = prev_csig;
                                if set_prov_try {
                                    self.provisional_try_ret = prev_prov_try;
                                    self.provisional_result_ok = prev_prov_ok;
                                    self.provisional_result_err = prev_prov_err;
                                    self.arg_future_output = prev_arg_rfo_let;
                                    self.layer_subscriber_hint = prev_layer_sub;
                                    self.try_err_hint = prev_try_err_let;
                                }
                                None
                            }
                        };
                        let bind_ty = ann_ty
                            .or_else(|| hir_init.as_ref().map(|e| e.ty))
                            .ok_or_else(|| {
                                RustError::new(
                                    Phase::Sema,
                                    st.span,
                                    "cannot infer type for uninitialized `let` binding",
                                )
                            })?;

                        if let Some(eb) = else_blk {
                            let init_expr = hir_init.ok_or_else(|| {
                                RustError::new(
                                    Phase::Sema,
                                    st.span,
                                    "`let ... else` requires initializer",
                                )
                            })?;
                            // In `let <pat> = <init> else { <eb> };`, `<eb>` runs only when
                            // `<pat>` does NOT match, so `<pat>` bindings must not be in scope
                            // while checking `<eb>`.
                            let hir_else = self.check_block(eb, Some(TY_NEVER))?;
                            let hpat = self.check_pat(pat, bind_ty)?;
                            let mexpr = HirExpr {
                                kind: HirExprKind::Match {
                                    scrutinee: Box::new(init_expr),
                                    arms: vec![
                                        HirMatchArm {
                                            pat: hpat,
                                            guard: None,
                                            body: HirExpr {
                                                kind: HirExprKind::Unit,
                                                ty: TY_UNIT,
                                                span: st.span,
                                            },
                                            span: st.span,
                                        },
                                        HirMatchArm {
                                            pat: HirPat {
                                                kind: HirPatKind::Wildcard,
                                                ty: bind_ty,
                                                span: eb.span,
                                            },
                                            guard: None,
                                            body: HirExpr {
                                                kind: HirExprKind::Block {
                                                    label_id: None,
                                                    block: hir_else,
                                                },
                                                ty: TY_NEVER,
                                                span: eb.span,
                                            },
                                            span: eb.span,
                                        },
                                    ],
                                    drop_before_else: true,
                                },
                                ty: TY_UNIT,
                                span: st.span,
                            };
                            stmts.push(HirStmt::Expr {
                                expr: mexpr,
                                span: st.span,
                            });
                        } else {
                            let before_locals = self.locals.len();
                            let hpat = self.check_pat(pat, bind_ty)?;
                            if let PatKind::Ident { name: lhs_name, .. } = &pat.kind {
                                if let Some(ref hi) = hir_init
                                    && let HirExprKind::Local(src_lid) = hi.kind
                                {
                                    let src_name = self.locals[src_lid.0 as usize].name.clone();
                                    if src_name != *lhs_name {
                                        if self.type_param_vars.contains(&src_name) {
                                            self.type_param_vars.insert(lhs_name.clone());
                                        }
                                        if let Some(hints) =
                                            self.param_trait_bound_hints.get(&src_name).cloned()
                                        {
                                            let prev =
                                                self.param_trait_bound_hints.get(lhs_name).cloned();
                                            ptbh_undo.push((lhs_name.clone(), prev));
                                            let entry = self
                                                .param_trait_bound_hints
                                                .entry(lhs_name.clone())
                                                .or_default();
                                            for h in hints {
                                                if !entry.contains(&h) {
                                                    entry.push(h);
                                                }
                                            }
                                        }
                                    }
                                } else if let Some(ref hi) = hir_init
                                    && let HirExprKind::CallDirect { callee, .. } = &hi.kind
                                    && let Some((owner_ty, owner_tids, ret_tids)) =
                                        self.sema.fn_ret_assoc_bounds.get(callee).cloned()
                                    && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                                        btids.iter().any(|bt| owner_tids.contains(bt))
                                            && self
                                                .sema
                                                .subst_stack
                                                .iter()
                                                .rev()
                                                .any(|s| s.types.get(gname) == Some(&owner_ty))
                                    })
                                {
                                    self.type_param_vars.insert(lhs_name.clone());
                                    let prev =
                                        self.param_trait_bound_hints.get(lhs_name).cloned();
                                    ptbh_undo.push((lhs_name.clone(), prev));
                                    let entry = self
                                        .param_trait_bound_hints
                                        .entry(lhs_name.clone())
                                        .or_default();
                                    for btid in ret_tids {
                                        let h = (btid, Vec::new());
                                        if !entry.contains(&h) {
                                            entry.push(h);
                                        }
                                    }
                                } else if let Some(ref hi) = hir_init
                                    && let HirExprKind::Field {
                                        base, field_idx, ..
                                    } = &hi.kind
                                    && let base_ty = self
                                        .sema
                                        .types
                                        .deref_inner(base.ty)
                                        .unwrap_or(base.ty)
                                    && let Some((sgid, _)) =
                                        self.sema.mono_type_origin.get(&base_ty).cloned()
                                    && let GenericTypeKind::Struct(sd) =
                                        &self.sema.generic_types[sgid.0 as usize].kind
                                    && let Some(fty_te) = match &sd.kind {
                                        StructKind::Named(fs) => {
                                            fs.get(*field_idx).map(|f| &f.ty)
                                        }
                                        StructKind::Tuple(fs) => {
                                            fs.get(*field_idx).map(|f| &f.ty)
                                        }
                                        StructKind::Unit => None,
                                    }
                                    && let peeled_fty_te = match &fty_te.kind {
                                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                        _ => fty_te,
                                    }
                                    && let TypeExprKind::Path { segs, args } = &peeled_fty_te.kind
                                    && segs.len() == 1
                                    && args.is_empty()
                                    && self
                                        .sema
                                        .generic_types[sgid.0 as usize]
                                        .generics
                                        .iter()
                                        .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
                                {
                                    // `let cx = self.cx;` or `let infcx = self.infcx;` where field
                                    // has generic type param `I` / `&Infcx`: propagate trait-bound
                                    // hints so inherent methods on the concrete type do not shadow
                                    // trait methods.
                                    let eff_bind_ty = self
                                        .sema
                                        .types
                                        .deref_inner(bind_ty)
                                        .unwrap_or(bind_ty);
                                    let mut field_hints: Vec<(TraitId, Vec<TypeId>)> = self
                                        .ty_trait_bound_hints
                                        .get(&eff_bind_ty)
                                        .cloned()
                                        .unwrap_or_default();
                                    for (gname, btids) in &self.type_param_trait_bounds {
                                        if self
                                            .sema
                                            .subst_stack
                                            .iter()
                                            .rev()
                                            .any(|s| s.types.get(gname) == Some(&eff_bind_ty))
                                        {
                                            for &btid in btids {
                                                if !field_hints.iter().any(|(t, _)| *t == btid) {
                                                    field_hints.push((btid, Vec::new()));
                                                }
                                            }
                                        }
                                    }
                                    if !field_hints.is_empty() {
                                        self.type_param_vars.insert(lhs_name.clone());
                                        let prev = self
                                            .param_trait_bound_hints
                                            .insert(lhs_name.clone(), field_hints);
                                        ptbh_undo.push((lhs_name.clone(), prev));
                                    }
                                } else if let Some(ie) = init {
                                    let mut assoc_hints = self.infer_assoc_ret_trait_bounds(ie);
                                    if !assoc_hints.is_empty() {
                                        let eff_bind_ty = self
                                            .sema
                                            .types
                                            .deref_inner(bind_ty)
                                            .unwrap_or(bind_ty);
                                        if let Some(thints) =
                                            self.ty_trait_bound_hints.get(&eff_bind_ty)
                                        {
                                            let mut merged: Vec<(TraitId, Vec<TypeId>)> =
                                                Vec::new();
                                            for h in thints {
                                                if !h.1.is_empty()
                                                    && assoc_hints.iter().any(|(t, _)| *t == h.0)
                                                    && !merged.contains(h)
                                                {
                                                    merged.push(h.clone());
                                                }
                                            }
                                            for h in assoc_hints {
                                                if !merged.contains(&h) {
                                                    merged.push(h);
                                                }
                                            }
                                            assoc_hints = merged;
                                        }
                                        let prev = self
                                            .param_trait_bound_hints
                                            .insert(lhs_name.clone(), assoc_hints);
                                        ptbh_undo.push((lhs_name.clone(), prev));
                                    } else if self.param_trait_bound_hints.contains_key(lhs_name) {
                                        let prev = self.param_trait_bound_hints.remove(lhs_name);
                                        ptbh_undo.push((lhs_name.clone(), prev));
                                    }
                                }
                            }
                            if hir_init.is_none() {
                                for idx in before_locals..self.locals.len() {
                                    self.uninit_locals.insert(LocalId(idx as u32));
                                }
                            }
                            stmts.push(HirStmt::Let {
                                pat: hpat,
                                init: hir_init,
                                span: st.span,
                            });
                        }
                    }
                    StmtKind::Item(_) => {
                        // Already registered in the block pre-pass above.
                    }
                    StmtKind::Expr { expr, has_semi } => {
                        let e = match self.check_expr(expr, None) {
                            Ok(e) => e,
                            Err(err) => {
                                if !did_recheck {
                                    let found = block_deferred_vecs.iter().find_map(
                                        |(lid, hir_idx, ast_idx, wl_snap, scope_snap)| {
                                            let dev = self.deferred_empty_vecs.get(lid)?;
                                            (dev.resolved_ty.is_some() && dev.used_before_push)
                                                .then(|| {
                                                    (
                                                        *lid,
                                                        *hir_idx,
                                                        *ast_idx,
                                                        *wl_snap,
                                                        scope_snap.clone(),
                                                    )
                                                })
                                        },
                                    );
                                    if let Some((lid, hir_idx, ast_idx, wl_snap, scope_snap)) =
                                        found
                                        && let Some(dev) = self.deferred_empty_vecs.remove(&lid)
                                        && let Some(real_ty) = dev.resolved_ty
                                    {
                                        block_deferred_vecs.retain(|(id, _, _, _, _)| *id != lid);
                                        did_recheck = true;
                                        self.rechecking_deferred_block = true;
                                        self.sema.discard_mono_worklist_from(wl_snap);
                                        let fresh_init =
                                            self.check_expr(&dev.init_expr, Some(real_ty))?;
                                        if let Some(HirStmt::Let { pat, init, .. }) =
                                            stmts.get_mut(hir_idx)
                                        {
                                            pat.ty = real_ty;
                                            *init = Some(fresh_init);
                                        }
                                        stmts.truncate(hir_idx + 1);
                                        if let Some(top) = self.scopes.last_mut() {
                                            *top = scope_snap;
                                        }
                                        start_stmt_idx = ast_idx + 1;
                                        continue 'recheck_block;
                                    }
                                }
                                return Err(err);
                            }
                        };
                        if e.ty == TY_NEVER {
                            diverged = true;
                        }
                        let _ = has_semi;
                        stmts.push(HirStmt::Expr {
                            expr: e,
                            span: st.span,
                        });
                    }
                }
            }

            let (tail, ty) = match &block.tail {
                Some(te) => {
                    let top_scope_depth = if self.captured_env.is_some() { 3 } else { 2 };
                    let tail_exp = expected
                        .or_else(|| labeled_loop_idx.and_then(|i| self.loops[i].break_ty))
                        .or(
                            if self.is_inferring_ret && self.scopes.len() <= top_scope_depth {
                                self.inferred_ret
                            } else {
                                None
                            },
                        );
                    let saved_tail_try_ok = self.try_ok_hint;
                    let set_tail_try_ok = tail_exp.is_none()
                        && self.scopes.len() <= 2
                        && self.is_inferring_ret
                        && self.inferred_ret.is_none()
                        && self.try_ok_hint.is_none()
                        && self.provisional_result_ok.is_some();
                    if set_tail_try_ok {
                        self.try_ok_hint = self.provisional_result_ok;
                    }
                    let e_res = (|| -> Result<HirExpr, RustError> {
                        Ok(
                            if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(fut_out) = self.rpit_future_output
                                && let ExprKind::Async {
                                    is_move,
                                    ret,
                                    body,
                                    capture_all_locals,
                                } = &te.kind
                            {
                                self.check_async_expr_with_out(
                                    *is_move,
                                    ret.as_deref(),
                                    body,
                                    *capture_all_locals,
                                    None,
                                    Some(fut_out),
                                    te.span,
                                )?
                            } else if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(fut_out) = self.rpit_future_output
                                && let ExprKind::Call { callee, args } = &te.kind
                                && args.len() == 1
                                && let ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } = &callee.kind
                                && parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && segs.last().map(String::as_str) == Some("ready")
                                && let Some(gfid) =
                                    self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                && self.sema.generic_fns[gfid.0 as usize].decl.generics.len() == 1
                                && let Some(ret_te) =
                                    self.sema.generic_fns[gfid.0 as usize].decl.ret.clone()
                                && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                                && let Some(rgid) = self.sema.resolve_generic_type_path(
                                    rsegs,
                                    self.sema.generic_fns[gfid.0 as usize].mod_id,
                                )
                                && let Ok(ready_ty) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(fut_out)],
                                    te.span,
                                )
                            {
                                self.check_expr(te, Some(ready_ty))?
                            } else if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(ih) = self.rpit_iter_item
                            {
                                if let ExprKind::Call { callee, args } = &te.kind
                                    && args.len() == 1
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && let Some((egid, prev_idx, prev_ty)) =
                                        self.provisional_either_arm
                                    && let Some((cand_egid, cand_vidx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    && cand_egid == egid
                                    && cand_vidx != prev_idx
                                    && cand_vidx < 2
                                    && prev_idx < 2
                                    && let Ok(harg) =
                                        self.check_iter_expr_with_item_hint(&args[0], ih)
                                    && let Ok(either_ty) = self.sema.instantiate_generic_type_mono(
                                        egid,
                                        if prev_idx == 0 {
                                            vec![MonoArg::Type(prev_ty), MonoArg::Type(harg.ty)]
                                        } else {
                                            vec![MonoArg::Type(harg.ty), MonoArg::Type(prev_ty)]
                                        },
                                        te.span,
                                    )
                                {
                                    let disc = match self.sema.types.get(either_ty) {
                                        TypeKind::Enum(et) => et
                                            .variants
                                            .get(cand_vidx)
                                            .map_or(cand_vidx as i128, |v| v.discriminant),
                                        _ => cand_vidx as i128,
                                    };
                                    HirExpr {
                                        kind: HirExprKind::EnumInit {
                                            variant_idx: cand_vidx,
                                            discriminant: disc,
                                            fields: vec![(0, harg)],
                                        },
                                        ty: either_ty,
                                        span: te.span,
                                    }
                                } else if let ExprKind::Call { callee, args } = &te.kind
                                    && args.len() == 1
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && matches!(
                                        segs.last().map(String::as_str),
                                        Some("Ok" | "Some")
                                    )
                                {
                                    let prev_arg0 = self.pending_arg0_hint.take();
                                    self.pending_arg0_hint = Some(PendingArgHint::IterItem(ih));
                                    let res = self.check_expr(te, None);
                                    self.pending_arg0_hint = prev_arg0;
                                    res?
                                } else {
                                    self.check_iter_expr_with_item_hint(te, ih)?
                                }
                            } else if tail_exp.is_none()
                                && let Some((pr_mod, pr_te, _)) =
                                    self.expected_partial_ty.clone().or_else(|| {
                                        (self.scopes.len() <= 2)
                                            .then(|| self.partial_rpit_ret.clone())
                                            .flatten()
                                    })
                                && pr_mod == self.mod_id
                                && let ExprKind::MethodCall {
                                    receiver,
                                    method,
                                    ty_args,
                                    args,
                                } = &te.kind
                                && method == "collect"
                                && ty_args.is_empty()
                                && args.is_empty()
                            {
                                let prev_ep = self.expected_partial_ty.take();
                                let hrecv = self.check_expr(receiver, None);
                                self.expected_partial_ty = prev_ep;
                                let hrecv = hrecv?;
                                let synthetic_targs = vec![GenericArg::Type(pr_te)];
                                self.check_method_call_on_hir(
                                    hrecv,
                                    receiver.span,
                                    method,
                                    &synthetic_targs,
                                    args,
                                    None,
                                    te.span,
                                    0,
                                )?
                            } else if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(fut_out) = self.rpit_future_output
                            {
                                let prev_rfo = self.arg_future_output.replace(fut_out);
                                let res = self.check_expr(te, tail_exp);
                                self.arg_future_output = prev_rfo;
                                res?
                            } else {
                                self.check_expr(te, tail_exp)?
                            },
                        )
                    })();
                    if set_tail_try_ok {
                        self.try_ok_hint = saved_tail_try_ok;
                    }
                    let e = e_res?;
                    let t = e.ty;
                    (Some(Box::new(e)), t)
                }
                None => (None, if diverged { TY_NEVER } else { TY_UNIT }),
            };

            struct DeferredRecheck {
                ast_idx: usize,
                hir_idx: usize,
                wl_snap: usize,
                scope_snap: BTreeMap<String, LocalId>,
                real_ty: TypeId,
                init_expr: Expr,
            }
            let mut recheck_target: Option<DeferredRecheck> = None;
            for (lid, hir_stmt_idx, ast_stmt_idx, wl_snap, scope_snap) in
                core::mem::take(&mut block_deferred_vecs)
            {
                if let Some(dev) = self.deferred_empty_vecs.remove(&lid) {
                    if let (Some(real_ty), Some(real_init)) = (dev.resolved_ty, dev.resolved_init) {
                        if dev.used_before_push && recheck_target.is_none() {
                            recheck_target = Some(DeferredRecheck {
                                ast_idx: ast_stmt_idx,
                                hir_idx: hir_stmt_idx,
                                wl_snap,
                                scope_snap,
                                real_ty,
                                init_expr: dev.init_expr,
                            });
                        } else if let Some(HirStmt::Let { pat, init, .. }) =
                            stmts.get_mut(hir_stmt_idx)
                        {
                            pat.ty = real_ty;
                            *init = Some(real_init);
                        }
                    } else if dev.allow_unit_fallback {
                        let unit_vty = self.locals[lid.0 as usize].ty;
                        let real_init = self.check_expr(&dev.init_expr, Some(unit_vty))?;
                        if let Some(HirStmt::Let { pat, init, .. }) = stmts.get_mut(hir_stmt_idx) {
                            pat.ty = unit_vty;
                            *init = Some(real_init);
                        }
                    } else {
                        self.check_expr(&dev.init_expr, None)?;
                    }
                }
            }
            if !did_recheck
                && let Some(DeferredRecheck {
                    ast_idx,
                    hir_idx,
                    wl_snap,
                    scope_snap,
                    real_ty,
                    init_expr,
                }) = recheck_target
            {
                did_recheck = true;
                self.rechecking_deferred_block = true;
                self.sema.discard_mono_worklist_from(wl_snap);
                let fresh_init = self.check_expr(&init_expr, Some(real_ty))?;
                if let Some(HirStmt::Let { pat, init, .. }) = stmts.get_mut(hir_idx) {
                    pat.ty = real_ty;
                    *init = Some(fresh_init);
                }
                stmts.truncate(hir_idx + 1);
                if let Some(top) = self.scopes.last_mut() {
                    *top = scope_snap;
                }
                start_stmt_idx = ast_idx + 1;
                continue;
            }
            break (tail, ty);
        };
        if did_recheck {
            self.rechecking_deferred_block = false;
            self.sema
                .resurrect_discarded_fns_in_block(&stmts, tail.as_deref());
        }
        for (k, prev) in ptbh_undo.into_iter().rev() {
            if let Some(v) = prev {
                self.param_trait_bound_hints.insert(k, v);
            } else {
                self.param_trait_bound_hints.remove(&k);
            }
        }

        if has_items && self.sema.mono_worklist.len() > block_wl_start {
            self.drain_local_worklist(block_wl_start, false);
        }

        Ok(HirBlock {
            stmts,
            tail,
            ty,
            span: block.span,
        })
    }

    fn infer_assoc_ret_trait_bounds(&mut self, ie: &Expr) -> Vec<(TraitId, Vec<TypeId>)> {
        let mut cur = ie;
        let mut unwrapped_wrapper = false;
        for _ in 0..8 {
            match &cur.kind {
                ExprKind::Block { block, .. } if block.stmts.is_empty() && block.tail.is_some() => {
                    cur = block.tail.as_deref().unwrap();
                }
                ExprKind::Try(inner) => {
                    cur = inner;
                    unwrapped_wrapper = true;
                }
                ExprKind::Match { scrutinee, arms }
                    if arms.len() == 2
                        && arms.iter().any(|a| {
                            matches!(
                                &a.pat.kind,
                                PatKind::TupleStruct { path, elems, .. }
                                    if matches!(
                                        path.last().map(String::as_str),
                                        Some("Ok" | "Some")
                                    ) && elems.len() == 1
                                        && matches!(
                                            &elems[0].kind,
                                            PatKind::Ident { name, .. }
                                                if is_var_path(&a.body, name)
                                        )
                            )
                        }) =>
                {
                    cur = scrutinee;
                    unwrapped_wrapper = true;
                }
                ExprKind::MethodCall {
                    receiver,
                    method,
                    args,
                    ..
                } if matches!(method.as_str(), "unwrap" | "expect") && args.len() <= 1 => {
                    cur = receiver;
                    unwrapped_wrapper = true;
                }
                _ => break,
            }
        }

        let mut cand_tids: Vec<TraitId> = Vec::new();
        let method_name: &str;
        match &cur.kind {
            ExprKind::MethodCall {
                receiver, method, ..
            } => {
                method_name = method.as_str();
                let mut rbase = receiver.as_ref();
                while let ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                    expr,
                } = &rbase.kind
                {
                    rbase = expr;
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &rbase.kind
                    && segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    let rname = segs[0].as_str();
                    if let Some(hints) = self.param_trait_bound_hints.get(rname) {
                        for &(tid, _) in hints {
                            if !cand_tids.contains(&tid) {
                                cand_tids.push(tid);
                            }
                        }
                    }
                    if rname == "self"
                        && let Some(self_hints) = self
                            .sema
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get("Self"))
                    {
                        for &(tid, _) in self_hints {
                            if !cand_tids.contains(&tid) {
                                cand_tids.push(tid);
                            }
                        }
                    }
                }
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path { segs, .. } = &callee.kind
                    && segs.len() >= 2
                    && let Some(tid) = self
                        .sema
                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    method_name = segs.last().unwrap().as_str();
                    cand_tids.push(tid);
                } else {
                    return Vec::new();
                }
            }
            _ => return Vec::new(),
        }
        if cand_tids.is_empty() {
            return Vec::new();
        }

        let mut expanded_tids = Vec::new();
        for tid in cand_tids {
            for stid in self.sema.collect_supertraits(tid) {
                if !expanded_tids.contains(&stid) {
                    expanded_tids.push(stid);
                }
            }
        }

        let mut out: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
        for tid in &expanded_tids {
            let ret_te_opt = self.sema.traits[tid.0 as usize]
                .decl
                .items
                .iter()
                .find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == method_name => f.ret.clone(),
                    _ => None,
                });
            let Some(mut ret_te) = ret_te_opt else {
                continue;
            };
            if unwrapped_wrapper
                && let TypeExprKind::Path { segs, args } = &ret_te.kind
                && matches!(segs.last().map(String::as_str), Some("Result" | "Option"))
                && let Some(GenericArg::Type(ok_te)) = args.first()
            {
                ret_te = ok_te.clone();
            }
            let assoc_name = match &ret_te.kind {
                TypeExprKind::Path { segs, args }
                    if segs.len() == 2 && segs[0] == "Self" && args.is_empty() =>
                {
                    Some(segs[1].clone())
                }
                TypeExprKind::Qualified { self_ty, assoc, .. }
                    if matches!(
                        &self_ty.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                    ) =>
                {
                    Some(assoc.clone())
                }
                _ => None,
            };
            let Some(aname) = assoc_name else {
                continue;
            };
            for search_tid in &expanded_tids {
                let tr_mod = self.sema.traits[search_tid.0 as usize].mod_id;
                let tba_opt = self.sema.traits[search_tid.0 as usize]
                    .decl
                    .items
                    .iter()
                    .find_map(|it| match it {
                        TraitItem::Type {
                            name,
                            trait_bound_args,
                            ..
                        } if *name == aname => Some(trait_bound_args.clone()),
                        _ => None,
                    });
                let Some(tba) = tba_opt else {
                    continue;
                };
                for (bpath, bargs) in tba {
                    if let Some(btid) = self.sema.resolve_trait_path(&bpath, tr_mod) {
                        let mut resolved = Vec::new();
                        let mut ok = true;
                        for ga in &bargs {
                            if let GenericArg::Type(te) = ga {
                                if let Ok(rt) = self.sema.resolve_type(te, tr_mod, self.self_ty) {
                                    resolved.push(rt);
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if ok {
                            let pair = (btid, resolved);
                            if !out.contains(&pair) {
                                out.push(pair);
                            }
                        }
                    }
                }
            }
            if !out.is_empty() {
                break;
            }
        }
        out
    }

    #[inline(never)]
    fn drain_local_worklist(&mut self, wl_start: usize, mod_only: bool) {
        let saved_subst = core::mem::take(&mut self.sema.subst_stack);
        loop {
            let mut batch = Vec::new();
            let mut keep_rest = Vec::new();
            if self.sema.mono_worklist.len() > wl_start {
                for pf in self.sema.mono_worklist.drain(wl_start..) {
                    if !mod_only || pf.mod_id == self.mod_id {
                        batch.push(pf);
                    } else {
                        keep_rest.push(pf);
                    }
                }
                self.sema.mono_worklist.extend(keep_rest);
            }
            if batch.is_empty() {
                break;
            }
            for pf in batch {
                let fpath = self.sema.files[pf.file.0 as usize].path.clone();
                let subst = pf.subst.clone();
                let fn_name_for_err = pf.decl.name.clone();
                let res = if let Some(s) = subst.clone() {
                    self.sema.push_subst(s);
                    let r = self.sema.check_fn_body(pf);
                    self.sema.pop_subst();
                    r
                } else {
                    self.sema.check_fn_body(pf)
                };
                match res {
                    Ok(hf) => self.sema.completed_hir_fns.push(hf),
                    Err(mut e) => {
                        if e.file.is_none() {
                            e.file = Some(fpath.clone());
                        }
                        self.sema.attach_mono_err_ctx(
                            &mut e,
                            &fpath,
                            &fn_name_for_err,
                            subst.as_ref(),
                        );
                        self.sema.errors.push(e);
                    }
                }
            }
        }
        self.sema.subst_stack = saved_subst;
    }

    fn infer_zero_arg_closure_opt_tuple_ret(
        &mut self,
        fn_name: &str,
        cbody: &Expr,
        rem_stmts: &[Stmt],
        block_tail: Option<&Expr>,
        span: Span,
    ) -> Option<TypeId> {
        let ExprKind::Block { block: cblk, .. } = &cbody.kind else {
            return None;
        };
        let tail = cblk.tail.as_deref()?;
        let (is_some, ret_elems) = match &tail.kind {
            ExprKind::Call { callee, args }
                if args.len() == 1
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, .. } if segs.last().map(String::as_str) == Some("Some")
                    )
                    && let ExprKind::Tuple(es) = &args[0].kind =>
            {
                (true, es.as_slice())
            }
            _ => return None,
        };
        if !is_some || ret_elems.is_empty() {
            return None;
        }
        fn find_match_in_expr<'a>(
            e: &'a Expr,
            fn_name: &str,
            arity: usize,
        ) -> Option<(&'a [Pat], &'a Expr)> {
            if let ExprKind::Match { scrutinee, arms } = &e.kind
                && let ExprKind::Call { callee, args } = &scrutinee.kind
                && args.is_empty()
                && is_var_path(callee, fn_name)
            {
                for arm in arms {
                    if let PatKind::TupleStruct {
                        path,
                        elems: fields,
                        rest_pos: None,
                    } = &arm.pat.kind
                        && path.last().map(String::as_str) == Some("Some")
                        && fields.len() == 1
                        && let PatKind::Tuple {
                            elems: pats,
                            rest_pos: None,
                        } = &fields[0].kind
                        && pats.len() == arity
                    {
                        return Some((pats.as_slice(), &arm.body));
                    }
                }
            }
            None
        }
        let mut match_arms: Option<(&[Pat], &Expr)> = None;
        for st in rem_stmts {
            if let StmtKind::Expr { expr, .. } = &st.kind
                && let Some(m) = find_match_in_expr(expr, fn_name, ret_elems.len())
            {
                match_arms = Some(m);
                break;
            }
        }
        if match_arms.is_none()
            && let Some(bt) = block_tail
        {
            match_arms = find_match_in_expr(bt, fn_name, ret_elems.len());
        }
        let (pat_elems, arm_body) = match_arms?;
        let mut slot_tys = Vec::with_capacity(ret_elems.len());
        let mut had_ref_wrap = false;
        for (re, pe) in ret_elems.iter().zip(pat_elems.iter()) {
            let PatKind::Ident { name: pname, .. } = &pe.kind else {
                return None;
            };
            let ht = self.scan_expr_for_var_hint(pname, arm_body)?;
            if !self.sema.types.is_unsized(ht) {
                slot_tys.push(ht);
                continue;
            }
            // Unsized deref target (e.g. `[Unalign<ResourceData>]` from `&resources`):
            // check if the returned var is bound inside `cblk` by a `Ref::from_*` call.
            let ExprKind::Path { segs: rsegs, .. } = &re.kind else {
                return None;
            };
            if rsegs.len() != 1 {
                return None;
            }
            let rvar = &rsegs[0];
            let mut wrapped: Option<TypeId> = None;
            for cs in &cblk.stmts {
                if let StmtKind::Let {
                    pat: cpat,
                    init: Some(cinit),
                    ..
                } = &cs.kind
                    && let PatKind::Tuple { elems: cpats, .. } = &cpat.kind
                    && cpats.first().is_some_and(
                        |p| matches!(&p.kind, PatKind::Ident { name, .. } if name.as_str() == rvar.as_str()),
                    )
                {
                    let mut cur = cinit;
                    loop {
                        match &cur.kind {
                            ExprKind::Try(inner) => cur = inner,
                            ExprKind::MethodCall {
                                receiver, method, ..
                            } if matches!(
                                method.as_str(),
                                "ok" | "unwrap" | "expect" | "ok_or" | "ok_or_else"
                            ) =>
                            {
                                cur = receiver;
                            }
                            _ => break,
                        }
                    }
                    if let ExprKind::Call { callee, args } = &cur.kind
                        && !args.is_empty()
                        && let ExprKind::Path { segs: fsegs, .. } = &callee.kind
                        && fsegs.len() >= 2
                        && let Some(rgid) = self
                            .sema
                            .resolve_generic_type_path(&fsegs[..fsegs.len() - 1], self.mod_id)
                        && let Some(b_ty) = self.quick_infer_expr_ty(&args[0])
                        && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(b_ty), MonoArg::Type(ht)],
                            span,
                        )
                    {
                        wrapped = Some(rty);
                        had_ref_wrap = true;
                        break;
                    }
                }
            }
            slot_tys.push(wrapped?);
        }
        if !had_ref_wrap {
            return None;
        }
        let tup_ty = self.sema.types.intern_tuple(slot_tys);
        let ogid = self.sema.core_option_gid()?;
        self.sema
            .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(tup_ty)], span)
            .ok()
    }

    fn infer_then_generic_tuple_hint(
        &mut self,
        var_name: &str,
        ie: &Expr,
        rem_stmts: &[Stmt],
        block_tail: Option<&Expr>,
    ) -> Option<TypeId> {
        // Infer `let x = cond.then(|| recv.method(...));` where `method` returns a generic
        // tuple `(A<T>, B<T>)` and a downstream `let (_, b) = x.as_ref().unwrap();` constrains
        // only a subset of the tuple's slots.
        let ExprKind::MethodCall {
            method: then_m,
            args: then_args,
            ..
        } = &ie.kind
        else {
            return None;
        };
        if then_m != "then" || then_args.len() != 1 {
            return None;
        }
        let ExprKind::Closure {
            params: cparams,
            body: cbody,
            ..
        } = &then_args[0].kind
        else {
            return None;
        };
        if !cparams.is_empty() {
            return None;
        }
        let mut call_e = cbody.as_ref();
        while let ExprKind::Block { block: b, .. } = &call_e.kind {
            if b.stmts.is_empty()
                && let Some(t) = b.tail.as_deref()
            {
                call_e = t;
            } else {
                break;
            }
        }
        let ExprKind::MethodCall {
            receiver: call_recv,
            method: call_m,
            ty_args: call_targs,
            ..
        } = &call_e.kind
        else {
            return None;
        };
        if !call_targs.is_empty() {
            return None;
        }
        let rty_raw = self.quick_infer_expr_ty(call_recv)?;
        let rty = self.sema.types.deref_inner(rty_raw).unwrap_or(rty_raw);
        let (_, imp_subst, fdecl, _, fn_mod, _) =
            self.sema.find_generic_impl_method(rty, call_m)?;
        if fdecl.generics.is_empty() {
            return None;
        }
        let ret_te = fdecl.ret.as_ref()?;
        let TypeExprKind::Tuple(ret_elems) = &ret_te.kind else {
            return None;
        };
        if ret_elems.len() < 2 {
            return None;
        }
        let ogid = self.sema.core_option_gid()?;

        fn is_var_opt_unwrap(e: &Expr, var: &str) -> bool {
            let mut cur = e;
            loop {
                match &cur.kind {
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        args,
                        ..
                    } if matches!(
                        method.as_str(),
                        "unwrap" | "expect" | "as_ref" | "as_mut" | "clone"
                    ) && (args.is_empty() || method == "expect") =>
                    {
                        cur = receiver.as_ref();
                    }
                    ExprKind::Unary {
                        op: UnaryOp::Deref | UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                        expr,
                    } => {
                        cur = expr.as_ref();
                    }
                    _ => return is_var_path(cur, var),
                }
            }
        }

        fn scan_stmts_for_partial_tuple(
            this: &mut BodyChecker<'_>,
            var: &str,
            arity: usize,
            stmts: &[Stmt],
            tail: Option<&Expr>,
            out: &mut [Option<TypeId>],
        ) {
            for (i, st) in stmts.iter().enumerate() {
                match &st.kind {
                    StmtKind::Let {
                        pat,
                        init: Some(linit),
                        ..
                    } => {
                        if let PatKind::Tuple {
                            elems,
                            rest_pos: None,
                        } = &pat.kind
                            && elems.len() == arity
                            && is_var_opt_unwrap(linit, var)
                        {
                            let rest = &stmts[i + 1..];
                            for (j, ep) in elems.iter().enumerate() {
                                if out[j].is_none()
                                    && let PatKind::Ident {
                                        name: bname,
                                        subpat: None,
                                        ..
                                    } = &ep.kind
                                    && let Some(bt) =
                                        this.scan_stmts_for_var_hint(bname, rest, tail, None)
                                {
                                    let inner = this.sema.types.deref_inner(bt).unwrap_or(bt);
                                    if !this.sema.types.is_unsized(inner) {
                                        out[j] = Some(inner);
                                    }
                                }
                            }
                        } else {
                            scan_expr_for_partial_tuple(this, var, arity, linit, out);
                        }
                        if ast_util::pat_binds_name(pat, var) {
                            return;
                        }
                    }
                    StmtKind::Expr { expr, .. } => {
                        scan_expr_for_partial_tuple(this, var, arity, expr, out);
                    }
                    _ => {}
                }
                if out.iter().any(Option::is_some) {
                    return;
                }
            }
            if let Some(t) = tail {
                scan_expr_for_partial_tuple(this, var, arity, t, out);
            }
        }

        fn scan_expr_for_partial_tuple(
            this: &mut BodyChecker<'_>,
            var: &str,
            arity: usize,
            e: &Expr,
            out: &mut [Option<TypeId>],
        ) {
            if out.iter().any(Option::is_some) {
                return;
            }
            match &e.kind {
                ExprKind::Block { block, .. }
                | ExprKind::Loop { body: block, .. }
                | ExprKind::While { body: block, .. } => {
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &block.stmts,
                        block.tail.as_deref(),
                        out,
                    );
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                }
                | ExprKind::IfLet {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        out,
                    );
                    if let Some(ee) = else_expr {
                        scan_expr_for_partial_tuple(this, var, arity, ee, out);
                    }
                }
                ExprKind::Match { arms, .. } => {
                    for arm in arms {
                        if !ast_util::pat_binds_name(&arm.pat, var) {
                            scan_expr_for_partial_tuple(this, var, arity, &arm.body, out);
                        }
                    }
                }
                ExprKind::For { pat, body, .. } if !ast_util::pat_binds_name(pat, var) => {
                    scan_stmts_for_partial_tuple(
                        this,
                        var,
                        arity,
                        &body.stmts,
                        body.tail.as_deref(),
                        out,
                    );
                }
                _ => {}
            }
        }

        let mut slots = vec![None; ret_elems.len()];
        scan_stmts_for_partial_tuple(
            self,
            var_name,
            ret_elems.len(),
            rem_stmts,
            block_tail,
            &mut slots,
        );
        if !slots.iter().any(Option::is_some) {
            return None;
        }
        let mut inf_t = BTreeMap::new();
        let mut inf_c = BTreeMap::new();
        for (rte, slot) in ret_elems.iter().zip(slots.iter()) {
            if let Some(st) = *slot {
                self.sema.unify_type_expr(
                    rte,
                    st,
                    &fdecl.generics,
                    &mut inf_t,
                    &mut inf_c,
                    fn_mod,
                    Some(rty),
                );
            }
        }
        if inf_t.is_empty() && inf_c.is_empty() {
            return None;
        }
        let mut resolved = Vec::with_capacity(ret_elems.len());
        for rte in ret_elems {
            let rt =
                self.try_resolve_under(rte, fn_mod, Some(rty), Some(&imp_subst), &inf_t, &inf_c)?;
            resolved.push(rt);
        }
        let tup_ty = self.sema.types.intern_tuple(resolved);
        self.sema
            .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(tup_ty)], ie.span)
            .ok()
    }

    fn infer_method_ret_from_next_call_assoc_bounds(
        &mut self,
        var_name: &str,
        recv: &Expr,
        method: &str,
        rem_stmts: &[Stmt],
        block_tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let rty = self.quick_infer_expr_ty(recv)?;
        let (gid, _) = self.sema.mono_type_origin.get(&rty).cloned()?;
        let (cur_impl_idx, mut cur_subst, cur_fdecl, _, cur_mod, _) =
            self.sema.find_generic_impl_method(rty, method)?;
        let ret_te = cur_fdecl.ret.as_ref()?;
        let TypeExprKind::Path {
            args: ref ret_args, ..
        } = ret_te.kind
        else {
            return None;
        };
        fn peel_single_block(mut e: &Expr) -> &Expr {
            while let ExprKind::Block { block: b, .. } = &e.kind {
                if b.stmts.is_empty()
                    && let Some(t) = b.tail.as_deref()
                {
                    e = t;
                } else {
                    break;
                }
            }
            e
        }
        let find_next_method = |e: &Expr| -> Option<(String, bool)> {
            let pe = peel_single_block(e);
            match &pe.kind {
                ExprKind::MethodCall {
                    receiver,
                    method: nm,
                    ..
                } if is_var_path(receiver, var_name) => Some((nm.clone(), false)),
                _ => None,
            }
        };
        let mut next_m: Option<(String, bool)> = None;
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(m) = find_next_method(expr) {
                        next_m = Some(m);
                        break;
                    }
                }
                StmtKind::Let { init: Some(e), .. } => {
                    if let Some(m) = find_next_method(e) {
                        next_m = Some(m);
                        break;
                    }
                }
                _ => {}
            }
        }
        if next_m.is_none()
            && let Some(bt) = block_tail
            && let Some((nm, _)) = find_next_method(bt)
        {
            next_m = Some((nm, true));
        }
        let (next_m, is_tail_call) = next_m?;
        if let Some((_, next_imp, next_fdecl, _)) =
            self.sema.find_generic_impl_for_type_template(gid, &next_m)
            && let TypeExprKind::Path {
                args: ref next_targs,
                ..
            } = next_imp.block.target.kind
            && next_targs.len() == ret_args.len()
        {
            let mut added = false;
            // Case A: next call is the block tail with `block_expected` (e.g.
            // `let ptr = unsafe { self.transmute_unchecked(...) }; unsafe { ptr.assume_alignment::<...>() }`),
            // where `next_fdecl.ret` carries `I::Validity` from `ptr` straight into `block_expected`!
            if is_tail_call
                && let Some(bexp) = block_expected
                && let Some(ref nret_te) = next_fdecl.ret
                && let Some((exp_gid, exp_margs)) = self.sema.mono_type_origin.get(&bexp).cloned()
                && exp_gid == gid
                && let TypeExprKind::Path {
                    args: ref nret_args,
                    ..
                } = nret_te.kind
                && nret_args.len() == ret_args.len()
            {
                let mut m_idx = 0usize;
                for (nr_ga, r_ga) in nret_args.iter().zip(ret_args.iter()) {
                    let (GenericArg::Type(nr_te), GenericArg::Type(r_te)) = (nr_ga, r_ga) else {
                        continue;
                    };
                    if let Some(&MonoArg::Type(exp_arg_ty)) = exp_margs.get(m_idx) {
                        if let (TypeExprKind::Tuple(nr_tup), TypeExprKind::Tuple(r_tup)) =
                            (&nr_te.kind, &r_te.kind)
                            && let TypeKind::Tuple(exp_tup) = self.sema.types.get(exp_arg_ty).clone()
                            && nr_tup.len() == r_tup.len()
                            && nr_tup.len() == exp_tup.elems.len()
                        {
                            for ((nre, re), &expe) in
                                nr_tup.iter().zip(r_tup.iter()).zip(exp_tup.elems.iter())
                            {
                                if let TypeExprKind::Path { segs, args } = &re.kind
                                    && segs.len() == 1
                                    && args.is_empty()
                                    && cur_fdecl.generics.iter().any(|gp| {
                                        matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                                    })
                                    && matches!(
                                        &nre.kind,
                                        TypeExprKind::Path { segs: ns, args: na }
                                            if ns.len() == 2 && na.is_empty()
                                    )
                                {
                                    cur_subst.types.insert(segs[0].clone(), expe);
                                    added = true;
                                }
                            }
                        } else if let TypeExprKind::Path { segs, args } = &r_te.kind
                            && segs.len() == 1
                            && args.is_empty()
                            && cur_fdecl.generics.iter().any(
                                |gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]),
                            )
                        {
                            cur_subst.types.insert(segs[0].clone(), exp_arg_ty);
                            added = true;
                        }
                    }
                    m_idx += 1;
                }
            }
            // Case B: `next_imp` constrains an invariant param via `assoc_bounds` or
            // `where_assoc_bounds` (e.g. `let ptr = ptr.recall_validity(); ptr.as_ref()`
            // where `as_ref` requires `I: Invariants<Alignment = Aligned, Validity = Valid>`).
            self.sema.sync_trait_impl_index();
            for (nga, rga) in next_targs.iter().zip(ret_args.iter()) {
                let (GenericArg::Type(nte), GenericArg::Type(rte)) = (nga, rga) else {
                    continue;
                };
                let TypeExprKind::Path {
                    segs: nsegs,
                    args: npargs,
                } = &nte.kind
                else {
                    continue;
                };
                if nsegs.len() != 1 || !npargs.is_empty() {
                    continue;
                }
                let mut assoc_bounds: Vec<(Vec<String>, String, TypeExpr)> = next_imp
                    .block
                    .generics
                    .iter()
                    .find_map(|gp| match gp {
                        GenericParam::Type {
                            name, assoc_bounds, ..
                        } if name == &nsegs[0] && !assoc_bounds.is_empty() => {
                            Some(assoc_bounds.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                for (lhs, tpath, aname, ate) in &next_imp.block.where_assoc_bounds {
                    if let TypeExprKind::Path { segs, args } = &lhs.kind
                        && segs.len() == 1
                        && args.is_empty()
                        && segs[0] == nsegs[0]
                    {
                        assoc_bounds.push((tpath.clone(), aname.clone(), ate.clone()));
                    }
                }
                if assoc_bounds.is_empty() {
                    continue;
                }
                let TypeExprKind::Tuple(ret_tup) = &rte.kind else {
                    continue;
                };
                for (tpath, assoc_name, bound_te) in assoc_bounds {
                    let Some(btid) = self.sema.resolve_trait_path(&tpath, next_imp.mod_id) else {
                        continue;
                    };
                    let Ok(bound_ty) = self.sema.resolve_type(&bound_te, next_imp.mod_id, None)
                    else {
                        continue;
                    };
                    let impl_idxs = self
                        .sema
                        .trait_impls_by_trait
                        .get(&btid)
                        .cloned()
                        .unwrap_or_default();
                    for tidx in impl_idxs {
                        let timp = &self.sema.trait_impls[tidx];
                        let TypeExprKind::Tuple(imp_tup) = &timp.block.target.kind else {
                            continue;
                        };
                        if imp_tup.len() != ret_tup.len() {
                            continue;
                        }
                        let rhs_ident = timp.block.items.iter().find_map(|it| match &it.kind {
                            ItemKind::TypeAlias { name, ty, .. } if *name == assoc_name => {
                                match &ty.kind {
                                    TypeExprKind::Path { segs, args }
                                        if segs.len() == 1 && args.is_empty() =>
                                    {
                                        Some(segs[0].clone())
                                    }
                                    _ => None,
                                }
                            }
                            _ => None,
                        });
                        let Some(rhs_ident) = rhs_ident else {
                            continue;
                        };
                        let Some(slot_idx) = imp_tup.iter().position(|e| {
                            matches!(
                                &e.kind,
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() && segs[0] == rhs_ident
                            )
                        }) else {
                            continue;
                        };
                        if let TypeExprKind::Path { segs, args } = &ret_tup[slot_idx].kind
                            && segs.len() == 1
                            && args.is_empty()
                            && cur_fdecl.generics.iter().any(|gp| {
                                matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
                            })
                        {
                            cur_subst.types.insert(segs[0].clone(), bound_ty);
                            added = true;
                            break;
                        }
                    }
                }
            }
            if added {
                let cur_imp_gens = self.sema.generic_impls[cur_impl_idx].block.generics.clone();
                self.sema.bind_generic_trait_bound_args(
                    &cur_imp_gens,
                    cur_mod,
                    Some(rty),
                    &mut cur_subst,
                );
                self.sema.push_subst(cur_subst);
                let res = self.sema.resolve_type(ret_te, cur_mod, Some(rty)).ok();
                self.sema.pop_subst();
                if res.is_some() {
                    return res;
                }
            }
        }
        self.infer_invariants_ptr_hint(rty, &next_m, recv.span)
    }

    fn find_loop_target(
        &self,
        label: Option<&str>,
        allow_block: bool,
        span: Span,
    ) -> Result<usize, RustError> {
        if let Some(lbl) = label {
            for (i, ctx) in self.loops.iter().enumerate().rev() {
                if ctx.label.as_deref() == Some(lbl) && (allow_block || !ctx.is_block) {
                    return Ok(i);
                }
            }
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("use of undeclared label `'{lbl}`"),
            ));
        }
        for (i, ctx) in self.loops.iter().enumerate().rev() {
            if !ctx.is_block {
                return Ok(i);
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            "break/continue outside of a loop",
        ))
    }

    fn is_diverging_expr(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Return { .. } | ExprKind::Break { .. } | ExprKind::Continue { .. } => true,
            ExprKind::Block { block, .. } => {
                if let Some(t) = block.tail.as_deref() {
                    Self::is_diverging_expr(t)
                } else {
                    block.stmts.last().is_some_and(|st| match &st.kind {
                        StmtKind::Expr { expr, .. } => Self::is_diverging_expr(expr),
                        _ => false,
                    })
                }
            }
            _ => false,
        }
    }

    fn expr_branches_have_unbound_generic(&mut self, expr: &Expr) -> bool {
        fn is_diverging_expr(e: &Expr) -> bool {
            BodyChecker::is_diverging_expr(e)
        }
        fn collect_live_branches<'b>(e: &'b Expr, out: &mut Vec<&'b Expr>) {
            match &e.kind {
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                }
                | ExprKind::IfLet {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    if let Some(t) = then_blk.tail.as_deref()
                        && !is_diverging_expr(t)
                    {
                        collect_live_branches(t, out);
                    }
                    if let Some(ee) = else_expr.as_deref()
                        && !is_diverging_expr(ee)
                    {
                        collect_live_branches(ee, out);
                    }
                }
                ExprKind::Match { arms, .. } => {
                    for a in arms {
                        if !is_diverging_expr(&a.body) {
                            collect_live_branches(&a.body, out);
                        }
                    }
                }
                ExprKind::Block { block, .. } => {
                    if let Some(t) = block.tail.as_deref()
                        && !is_diverging_expr(t)
                    {
                        let mut found_local_init = false;
                        for st in block.stmts.iter().rev() {
                            if let StmtKind::Let {
                                pat,
                                ty: None,
                                init: Some(ie),
                                ..
                            } = &st.kind
                            {
                                let mut bnames = Vec::new();
                                fn collect_pat_idents<'b>(p: &'b Pat, out: &mut Vec<&'b str>) {
                                    match &p.kind {
                                        PatKind::Ident { name, subpat, .. } => {
                                            out.push(name.as_str());
                                            if let Some(sp) = subpat {
                                                collect_pat_idents(sp, out);
                                            }
                                        }
                                        PatKind::Tuple { elems, .. }
                                        | PatKind::TupleStruct { elems, .. } => {
                                            for e in elems {
                                                collect_pat_idents(e, out);
                                            }
                                        }
                                        PatKind::Ref { inner, .. } => {
                                            collect_pat_idents(inner, out);
                                        }
                                        _ => {}
                                    }
                                }
                                collect_pat_idents(pat, &mut bnames);
                                if bnames.iter().any(|bn| ast_util::expr_mentions_ident(t, bn)) {
                                    out.push(ie);
                                    found_local_init = true;
                                    break;
                                }
                            }
                        }
                        if !found_local_init {
                            collect_live_branches(t, out);
                        }
                    }
                }
                _ => {
                    if !is_diverging_expr(e) {
                        out.push(e);
                    }
                }
            }
        }
        let mut leaves = Vec::new();
        collect_live_branches(expr, &mut leaves);
        if leaves.is_empty() {
            return false;
        }
        let is_concrete_ctor = |this: &mut Self, leaf: &Expr, vname: &str| {
            if let ExprKind::Call { callee, args } = &leaf.kind
                && args.len() == 1
                && let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().map(String::as_str) == Some(vname)
            {
                !expr_needs_inference_hint(&args[0]) && !this.expr_has_unbound_generic_ret(&args[0])
            } else {
                false
            }
        };
        if leaves.iter().any(|l| is_concrete_ctor(self, l, "Some")) {
            return false;
        }
        if leaves.iter().any(|l| is_concrete_ctor(self, l, "Ok"))
            && leaves.iter().any(|l| is_concrete_ctor(self, l, "Err"))
        {
            return false;
        }
        leaves.iter().all(|leaf| match &leaf.kind {
            ExprKind::Tuple(es) => es
                .iter()
                .any(|e| expr_needs_inference_hint(e) || self.expr_has_unbound_generic_ret(e)),
            _ => expr_needs_inference_hint(leaf) || self.expr_has_unbound_generic_ret(leaf),
        })
    }

    fn expr_is_concrete_non_generic(&mut self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if parent_ty_args.is_empty() && ty_args.is_empty() => {
                self.sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                    .is_none()
                    && self
                        .sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .is_some()
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    if self
                        .sema
                        .resolve_fn_path(segs, self.mod_id, self.self_ty)
                        .is_some()
                    {
                        return true;
                    }
                    if self
                        .sema
                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                        .is_none()
                        && self
                            .sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                            .is_some()
                    {
                        return true;
                    }
                }
                false
            }
            ExprKind::Block { block, .. } => block
                .tail
                .as_deref()
                .is_some_and(|t| self.expr_is_concrete_non_generic(t)),
            ExprKind::Try(inner) => self.expr_is_concrete_non_generic(inner),
            ExprKind::Match { scrutinee, arms } => {
                let live: Vec<&Expr> = arms
                    .iter()
                    .map(|a| &a.body)
                    .filter(|b| !Self::is_diverging_expr(b))
                    .collect();
                if live.is_empty() {
                    return false;
                }
                let scrut_concrete = !expr_needs_inference_hint(scrutinee)
                    && !self.expr_has_unbound_generic_ret(scrutinee);
                let is_concrete_arm = |this: &mut Self, b: &Expr| -> bool {
                    this.expr_is_concrete_non_generic(b)
                        || (scrut_concrete
                            && !expr_needs_inference_hint(b)
                            && !this.expr_has_unbound_generic_ret(b))
                };
                if live.iter().all(|b| is_concrete_arm(self, b)) {
                    return true;
                }
                fn unwrap_single_block(b: &Expr) -> &Expr {
                    match &b.kind {
                        ExprKind::Block { block, .. }
                            if block.stmts.is_empty() && block.tail.is_some() =>
                        {
                            block.tail.as_deref().unwrap()
                        }
                        _ => b,
                    }
                }
                fn is_ctor<'b>(b: &'b Expr, vname: &str) -> Option<&'b Expr> {
                    let b = unwrap_single_block(b);
                    if let ExprKind::Call { callee, args } = &b.kind
                        && args.len() == 1
                        && let ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } = &callee.kind
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                        && segs.last().map(String::as_str) == Some(vname)
                    {
                        Some(&args[0])
                    } else {
                        None
                    }
                }
                if live
                    .iter()
                    .all(|b| is_ctor(b, "Ok").is_some() || is_ctor(b, "Err").is_some())
                    && live
                        .iter()
                        .any(|b| is_ctor(b, "Ok").is_some_and(|a| is_concrete_arm(self, a)))
                    && live
                        .iter()
                        .any(|b| is_ctor(b, "Err").is_some_and(|a| is_concrete_arm(self, a)))
                {
                    return true;
                }
                if live.iter().all(|b| {
                    is_ctor(b, "Some").is_some()
                        || ast_util::is_bare_none_path(unwrap_single_block(b))
                }) && live
                    .iter()
                    .any(|b| is_ctor(b, "Some").is_some_and(|a| is_concrete_arm(self, a)))
                {
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn infer_vec_item_result_ok_hint(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        fn find_result_ok_te(te: &TypeExpr) -> Option<&TypeExpr> {
            match &te.kind {
                TypeExprKind::Path { segs, args } => {
                    if segs.last().map(String::as_str) == Some("Result")
                        && args.len() == 2
                        && let GenericArg::Type(ok_te) = &args[0]
                        && !type_expr_has_infer(ok_te)
                    {
                        return Some(ok_te);
                    }
                    args.iter().find_map(|ga| match ga {
                        GenericArg::Type(t) => find_result_ok_te(t),
                        _ => None,
                    })
                }
                TypeExprKind::Tuple(es) => es.iter().find_map(find_result_ok_te),
                _ => None,
            }
        }
        fn scan_expr(this: &mut BodyChecker<'_>, var: &str, e: &Expr) -> Option<TypeId> {
            match &e.kind {
                ExprKind::Try(inner) => scan_expr(this, var, inner),
                ExprKind::Call { callee, args } => {
                    if let ExprKind::Path { segs, .. } = &callee.kind
                        && let Some(gfid) = this.sema.resolve_generic_fn_path(segs, this.mod_id)
                    {
                        let (tpl_mod, tpl_gens, typed_params) = {
                            let tpl = &this.sema.generic_fns[gfid.0 as usize];
                            let ps: Vec<TypeExpr> = tpl
                                .decl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty.clone()),
                                    _ => None,
                                })
                                .collect();
                            (tpl.mod_id, tpl.decl.generics.clone(), ps)
                        };
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !is_var_path(a, var) {
                                continue;
                            }
                            if let TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } = &pte.kind
                                && psegs.len() == 1
                                && pargs.is_empty()
                                && let Some(GenericParam::Type { assoc_bounds, .. }) =
                                    tpl_gens.iter().find(|gp| {
                                        matches!(gp, GenericParam::Type { name: gn, .. } if gn == &psegs[0])
                                    })
                            {
                                for (tpath, aname, ate) in assoc_bounds {
                                    if tpath.last().map(String::as_str) == Some("IntoIterator")
                                        && aname == "Item"
                                        && let Some(ok_te) = find_result_ok_te(ate)
                                        && let Ok(ok_ty) =
                                            this.sema.resolve_type(ok_te, tpl_mod, None)
                                    {
                                        return Some(ok_ty);
                                    }
                                }
                            }
                        }
                    }
                    args.iter().find_map(|a| scan_expr(this, var, a))
                }
                ExprKind::Block { block, .. } => {
                    scan_stmts(this, var, &block.stmts, block.tail.as_deref())
                }
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                }
                | ExprKind::IfLet {
                    then_blk,
                    else_expr,
                    ..
                } => scan_stmts(this, var, &then_blk.stmts, then_blk.tail.as_deref())
                    .or_else(|| else_expr.as_deref().and_then(|ee| scan_expr(this, var, ee))),
                ExprKind::Match { arms, .. } => {
                    arms.iter().find_map(|a| scan_expr(this, var, &a.body))
                }
                _ => None,
            }
        }
        fn scan_stmts(
            this: &mut BodyChecker<'_>,
            var: &str,
            stmts: &[Stmt],
            tail: Option<&Expr>,
        ) -> Option<TypeId> {
            for st in stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => {
                        if let Some(t) = scan_expr(this, var, expr) {
                            return Some(t);
                        }
                    }
                    StmtKind::Let { pat, init, .. } => {
                        if let Some(ie) = init
                            && let Some(t) = scan_expr(this, var, ie)
                        {
                            return Some(t);
                        }
                        if matches!(&pat.kind, PatKind::Ident { name, .. } if name == var) {
                            return None;
                        }
                    }
                    StmtKind::Item(_) => {}
                }
            }
            tail.and_then(|t| scan_expr(this, var, t))
        }
        scan_stmts(self, var, stmts, tail)
    }

    fn is_core_vec_empty_init(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "Vec"
                    && matches!(
                        segs.last().map(String::as_str),
                        Some("new" | "with_capacity")
                    )
                    && let Some(raw_gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    Some(self.unwrap_generic_type_alias(raw_gid)) == self.sema.core_vec_gid()
                } else {
                    false
                }
            }
            ExprKind::Block { block, .. } => {
                block.stmts.len() == 1
                    && matches!(
                        &block.stmts[0].kind,
                        StmtKind::Let {
                            init: Some(inner),
                            ty: None,
                            else_blk: None,
                            ..
                        } if self.is_core_vec_empty_init(inner)
                    )
                    && block.tail.as_deref().is_some_and(|t| {
                        is_var_path(t, "__v")
                            || is_var_path(t, "__vec_lit")
                            || is_var_path(t, "__vec_buf")
                    })
            }
            _ => false,
        }
    }

    fn untyped_deferred_container_gid(&self, e: &Expr) -> Option<(GenericTypeId, bool)> {
        if self.is_core_vec_empty_init(e) {
            return self.sema.core_vec_gid().map(|g| (g, false));
        }
        if ast_util::is_bare_none_path(e) {
            return self.sema.core_option_gid().map(|g| (g, false));
        }
        if let ExprKind::Call { callee, args } = &e.kind
            && args.is_empty()
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.len() >= 2
            && matches!(
                segs[segs.len() - 2].as_str(),
                "FuturesUnordered" | "SelectAll"
            )
            && segs.last().map(String::as_str) == Some("new")
            && let Some(raw_gid) = self
                .sema
                .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
            && self.sema.generic_types[raw_gid.0 as usize].generics.len() == 1
        {
            return Some((raw_gid, true));
        }
        None
    }
}

fn stmts_have_mut_ref_on(name: &str, stmts: &[Stmt], tail: Option<&Expr>) -> bool {
    fn expr_has_mut_ref(name: &str, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOfMut,
                expr,
            } => is_var_path(expr, name) || expr_has_mut_ref(name, expr),
            ExprKind::Unary { expr, .. }
            | ExprKind::Try(expr)
            | ExprKind::Cast { expr, .. }
            | ExprKind::Field { base: expr, .. } => expr_has_mut_ref(name, expr),
            ExprKind::Call { callee, args } => {
                expr_has_mut_ref(name, callee) || args.iter().any(|a| expr_has_mut_ref(name, a))
            }
            ExprKind::MethodCall { receiver, args, .. } => {
                expr_has_mut_ref(name, receiver) || args.iter().any(|a| expr_has_mut_ref(name, a))
            }
            ExprKind::Closure { body, .. } => expr_has_mut_ref(name, body),
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::While { body: block, .. }
            | ExprKind::WhileLet { body: block, .. }
            | ExprKind::For { body: block, .. } => {
                stmts_have_mut_ref_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                expr_has_mut_ref(name, cond)
                    || stmts_have_mut_ref_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_mut_ref(name, ee))
            }
            ExprKind::IfLet {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } => {
                expr_has_mut_ref(name, scrutinee)
                    || stmts_have_mut_ref_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_mut_ref(name, ee))
            }
            ExprKind::Match { scrutinee, arms } => {
                expr_has_mut_ref(name, scrutinee)
                    || arms.iter().any(|a| expr_has_mut_ref(name, &a.body))
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                es.iter().any(|x| expr_has_mut_ref(name, x))
            }
            _ => false,
        }
    }
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Expr { expr, .. } => expr_has_mut_ref(name, expr),
        StmtKind::Let { init, else_blk, .. } => {
            init.as_ref().is_some_and(|e| expr_has_mut_ref(name, e))
                || else_blk
                    .as_ref()
                    .is_some_and(|b| stmts_have_mut_ref_on(name, &b.stmts, b.tail.as_deref()))
        }
        StmtKind::Item(_) => false,
    }) || tail.is_some_and(|t| expr_has_mut_ref(name, t))
}

fn stmts_have_push_on(name: &str, stmts: &[Stmt], tail: Option<&Expr>) -> bool {
    fn expr_has_push_on(name: &str, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } => {
                if method == "push"
                    && ty_args.is_empty()
                    && args.len() == 1
                    && is_var_path(receiver, name)
                {
                    return true;
                }
                expr_has_push_on(name, receiver) || args.iter().any(|a| expr_has_push_on(name, a))
            }
            ExprKind::Block { block, .. } => {
                stmts_have_push_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                expr_has_push_on(name, cond)
                    || stmts_have_push_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_push_on(name, ee))
            }
            ExprKind::IfLet {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } => {
                expr_has_push_on(name, scrutinee)
                    || stmts_have_push_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_push_on(name, ee))
            }
            ExprKind::Match { scrutinee, arms } => {
                expr_has_push_on(name, scrutinee)
                    || arms.iter().any(|a| expr_has_push_on(name, &a.body))
            }
            ExprKind::Loop { body, .. } => {
                stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::While { cond, body, .. } => {
                expr_has_push_on(name, cond)
                    || stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::WhileLet {
                scrutinee, body, ..
            } => {
                expr_has_push_on(name, scrutinee)
                    || stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::For { iter, body, .. } => {
                expr_has_push_on(name, iter)
                    || stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::Call { callee, args } => {
                expr_has_push_on(name, callee) || args.iter().any(|a| expr_has_push_on(name, a))
            }
            ExprKind::Closure { body, .. } => expr_has_push_on(name, body),
            ExprKind::Async { body, .. } => {
                stmts_have_push_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::Array(es) | ExprKind::Tuple(es) => {
                es.iter().any(|e| expr_has_push_on(name, e))
            }
            ExprKind::Unary { expr, .. }
            | ExprKind::Try(expr)
            | ExprKind::Cast { expr, .. }
            | ExprKind::Field { base: expr, .. } => expr_has_push_on(name, expr),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                expr_has_push_on(name, lhs) || expr_has_push_on(name, rhs)
            }
            ExprKind::Return { value: Some(v) } | ExprKind::Break { value: Some(v), .. } => {
                expr_has_push_on(name, v)
            }
            _ => false,
        }
    }
    for st in stmts {
        match &st.kind {
            StmtKind::Let {
                pat,
                init,
                else_blk,
                ..
            } => {
                if init.as_ref().is_some_and(|e| expr_has_push_on(name, e))
                    || else_blk
                        .as_ref()
                        .is_some_and(|b| stmts_have_push_on(name, &b.stmts, b.tail.as_deref()))
                {
                    return true;
                }
                if matches!(&pat.kind, PatKind::Ident { name: pn, .. } if pn == name) {
                    return false;
                }
            }
            StmtKind::Expr { expr, .. } => {
                if expr_has_push_on(name, expr) {
                    return true;
                }
            }
            StmtKind::Item(_) => {}
        }
    }
    tail.is_some_and(|t| expr_has_push_on(name, t))
}

fn stmts_have_assign_on(name: &str, stmts: &[Stmt], tail: Option<&Expr>) -> bool {
    fn expr_has_assign_on(name: &str, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Assign { lhs, rhs } => {
                is_var_path(lhs, name) || expr_has_assign_on(name, rhs)
            }
            ExprKind::Block { block, .. } => {
                stmts_have_assign_on(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                expr_has_assign_on(name, cond)
                    || stmts_have_assign_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_assign_on(name, ee))
            }
            ExprKind::IfLet {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } => {
                expr_has_assign_on(name, scrutinee)
                    || stmts_have_assign_on(name, &then_blk.stmts, then_blk.tail.as_deref())
                    || else_expr
                        .as_deref()
                        .is_some_and(|ee| expr_has_assign_on(name, ee))
            }
            ExprKind::Match { scrutinee, arms } => {
                expr_has_assign_on(name, scrutinee)
                    || arms.iter().any(|a| expr_has_assign_on(name, &a.body))
            }
            ExprKind::Loop { body, .. } => {
                stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::While { cond, body, .. } => {
                expr_has_assign_on(name, cond)
                    || stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::WhileLet {
                scrutinee, body, ..
            } => {
                expr_has_assign_on(name, scrutinee)
                    || stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            ExprKind::For { iter, body, .. } => {
                expr_has_assign_on(name, iter)
                    || stmts_have_assign_on(name, &body.stmts, body.tail.as_deref())
            }
            _ => false,
        }
    }
    for st in stmts {
        match &st.kind {
            StmtKind::Let {
                pat,
                init,
                else_blk,
                ..
            } => {
                if init.as_ref().is_some_and(|e| expr_has_assign_on(name, e))
                    || else_blk
                        .as_ref()
                        .is_some_and(|b| stmts_have_assign_on(name, &b.stmts, b.tail.as_deref()))
                {
                    return true;
                }
                if matches!(&pat.kind, PatKind::Ident { name: pn, .. } if pn == name) {
                    return false;
                }
            }
            StmtKind::Expr { expr, .. } => {
                if expr_has_assign_on(name, expr) {
                    return true;
                }
            }
            StmtKind::Item(_) => {}
        }
    }
    tail.is_some_and(|t| expr_has_assign_on(name, t))
}

fn patch_provisional_either_block(blk: &mut HirBlock, ty: TypeId, vidx: usize, disc: i128) {
    for st in &mut blk.stmts {
        match st {
            HirStmt::Let { init: Some(e), .. } | HirStmt::Expr { expr: e, .. } => {
                patch_provisional_either_expr(e, ty, vidx, disc)
            }
            _ => {}
        }
    }
    if let Some(t) = blk.tail.as_deref_mut() {
        patch_provisional_either_expr(t, ty, vidx, disc);
    }
}

pub(super) fn patch_provisional_either_expr(e: &mut HirExpr, ty: TypeId, vidx: usize, disc: i128) {
    match &mut e.kind {
        HirExprKind::Return { value: Some(rv) } => {
            if rv.ty == TY_UNIT
                && let HirExprKind::EnumInit {
                    variant_idx,
                    discriminant,
                    ..
                } = &mut rv.kind
                && *variant_idx == vidx
            {
                *discriminant = disc;
                rv.ty = ty;
            } else {
                patch_provisional_either_expr(rv, ty, vidx, disc);
            }
        }
        HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
            patch_provisional_either_block(block, ty, vidx, disc);
        }
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            patch_provisional_either_expr(cond, ty, vidx, disc);
            patch_provisional_either_block(then_blk, ty, vidx, disc);
            if let Some(ee) = else_expr.as_deref_mut() {
                patch_provisional_either_expr(ee, ty, vidx, disc);
            }
        }
        HirExprKind::Match {
            scrutinee, arms, ..
        } => {
            patch_provisional_either_expr(scrutinee, ty, vidx, disc);
            for a in arms {
                if let Some(g) = &mut a.guard {
                    patch_provisional_either_expr(g, ty, vidx, disc);
                }
                patch_provisional_either_expr(&mut a.body, ty, vidx, disc);
            }
        }
        HirExprKind::Break { value: Some(v), .. }
        | HirExprKind::Unary { expr: v, .. }
        | HirExprKind::Cast { expr: v } => patch_provisional_either_expr(v, ty, vidx, disc),
        HirExprKind::Binary { lhs, rhs, .. }
        | HirExprKind::Assign { lhs, rhs }
        | HirExprKind::CompoundAssign { lhs, rhs, .. } => {
            patch_provisional_either_expr(lhs, ty, vidx, disc);
            patch_provisional_either_expr(rhs, ty, vidx, disc);
        }
        _ => {}
    }
}
