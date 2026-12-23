//! Principled trait- and signature-driven container/projection queries built on `InferCx`.
//!
//! Replaces ad-hoc container-name lists (`HashMap`, `IndexMap`, `IndexVec`, `SmallVec`, ...)
//! with real `FromIterator`, `IntoIterator`, `Deref`, and `Index` trait solving.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::TypeId;

use super::super::body::BodyChecker;
use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::traits::{Obligation, TraitPredicate};
use super::{InferArg, InferCx, InferSubst, InferTy, InferTyId};

/// Lower a generic type (including generic type aliases) with explicit `pargs`
/// (turning `_` into fresh inference variables and padding omitted trailing
/// parameters with fresh variables / defaults).
fn lower_adt_with_args(
    cx: &mut InferCx,
    bc: &mut BodyChecker<'_>,
    raw_gid: GenericTypeId,
    pargs: &[GenericArg],
) -> InferTyId {
    let tpl = bc.sema.generic_types[raw_gid.0 as usize].clone();
    let cur_self = bc.self_ty.map(|st| cx.concrete(st));
    let mut subst = InferSubst::default();
    let mut infer_args = Vec::with_capacity(tpl.generics.len());
    for (idx, gp) in tpl.generics.iter().enumerate() {
        match gp {
            GenericParam::Type(tp) => {
                let v = if let Some(GenericArg::Type(ate)) = pargs.get(idx) {
                    cx.lower_type_expr(bc.sema, ate, bc.mod_id, cur_self, &InferSubst::default())
                } else if let Some(def_te) = &tp.default {
                    cx.lower_type_expr(bc.sema, def_te, tpl.mod_id, None, &subst)
                } else {
                    cx.fresh_ty_var()
                };
                subst.types.insert(tp.name.clone(), v);
                infer_args.push(InferArg::Type(v));
            }
            GenericParam::Const(cp) => {
                let c = if let Some(GenericArg::Const(ace)) = pargs.get(idx) {
                    cx.lower_const_expr(bc.sema, ace, bc.mod_id, &InferSubst::default())
                } else if let Some(def_ce) = &cp.default {
                    cx.lower_const_expr(bc.sema, def_ce, tpl.mod_id, &subst)
                } else {
                    cx.fresh_const_var()
                };
                subst.consts.insert(cp.name.clone(), c);
                infer_args.push(InferArg::Const(c));
            }
        }
    }
    if let GenericTypeKind::Alias(alias_te) = &tpl.kind {
        cx.lower_type_expr(bc.sema, alias_te, tpl.mod_id, None, &subst)
    } else {
        cx.alloc(InferTy::Adt {
            gid: raw_gid,
            args: infer_args,
        })
    }
}

/// Given a concrete container type `container_ty`, solve `container_ty: FromIterator<?Item>`
/// and return `?Item`. Works for any collection (`HashMap`, `BTreeMap`, `IndexMap`, `IndexSet`,
/// `SmallVec`, `IndexVec`, or any user-defined type implementing `FromIterator`).
pub(in crate::rust::sema) fn solve_from_iterator_item(
    bc: &mut BodyChecker<'_>,
    container_ty: TypeId,
    span: Span,
) -> Option<TypeId> {
    let fi_tid = bc.sema.core_trait_id("iter", "FromIterator")?;
    let mut cx = InferCx::new();
    let self_id = cx.concrete(container_ty);
    let item_var = cx.fresh_ty_var();
    cx.obligations.push(Obligation::Trait(TraitPredicate {
        self_ty: self_id,
        trait_id: fi_tid,
        args: vec![InferArg::Type(item_var)],
        assoc_eqs: Vec::new(),
    }));
    cx.solve_obligations(bc.sema);
    cx.materialize(bc.sema, item_var, span)
}

/// Solve `raw_gid<pargs...>: FromIterator<item_ty>`, optionally constrained by an
/// outer `expected` type (either directly matching or via `Deref<Target = expected>`),
/// and materialize the resulting container `TypeId`.
pub(in crate::rust::sema) fn solve_from_iterator_container(
    bc: &mut BodyChecker<'_>,
    raw_gid: GenericTypeId,
    pargs: &[GenericArg],
    item_ty: TypeId,
    expected: Option<TypeId>,
    span: Span,
) -> Option<TypeId> {
    let fi_tid = bc.sema.core_trait_id("iter", "FromIterator")?;
    let mut cx = InferCx::new();
    let coll_id = lower_adt_with_args(&mut cx, bc, raw_gid, pargs);
    let item_id = cx.concrete(item_ty);
    cx.obligations.push(Obligation::Trait(TraitPredicate {
        self_ty: coll_id,
        trait_id: fi_tid,
        args: vec![InferArg::Type(item_id)],
        assoc_eqs: Vec::new(),
    }));
    if let Some(exp) = expected {
        let exp_id = cx.concrete(exp);
        let snap = cx.snapshot();
        if cx.unify(bc.sema, coll_id, exp_id).is_err() {
            cx.rollback(snap);
            if let Some(dtid) = bc.sema.core_trait_id("ops", "Deref") {
                cx.obligations.push(Obligation::Projection {
                    target: exp_id,
                    self_ty: coll_id,
                    trait_id: Some(dtid),
                    trait_args: Vec::new(),
                    assoc: String::from("Target"),
                });
            }
        }
    }
    cx.solve_obligations(bc.sema);
    cx.materialize(bc.sema, coll_id, span)
}

/// Solve `raw_gid<?...>: IntoIterator<Item = item_ty>` and materialize the
/// resulting iterable container `TypeId` (works for `Option<T>`, `Vec<T>`,
/// sets, maps, and any user-defined `IntoIterator` type).
pub(in crate::rust::sema) fn solve_into_iter_container(
    bc: &mut BodyChecker<'_>,
    raw_gid: GenericTypeId,
    item_ty: TypeId,
    span: Span,
) -> Option<TypeId> {
    let ii_tid = bc.sema.core_trait_id("iter", "IntoIterator")?;
    let mut cx = InferCx::new();
    let coll_id = lower_adt_with_args(&mut cx, bc, raw_gid, &[]);
    let item_id = cx.concrete(item_ty);
    cx.obligations.push(Obligation::Projection {
        target: item_id,
        self_ty: coll_id,
        trait_id: Some(ii_tid),
        trait_args: Vec::new(),
        assoc: String::from("Item"),
    });
    cx.solve_obligations(bc.sema);
    cx.materialize(bc.sema, coll_id, span)
}

/// Solve `raw_gid<pargs...>: Deref<Target = deref_target_ty>` and materialize the
/// owning ADT type (e.g. `&iter.collect::<Coll<_, _>>()` coerced to `&Slice<I, T>`).
pub(in crate::rust::sema) fn solve_deref_target_adt(
    bc: &mut BodyChecker<'_>,
    raw_gid: GenericTypeId,
    pargs: &[GenericArg],
    deref_target_ty: TypeId,
    span: Span,
) -> Option<TypeId> {
    let dtid = bc.sema.core_trait_id("ops", "Deref")?;
    let mut cx = InferCx::new();
    let coll_id = lower_adt_with_args(&mut cx, bc, raw_gid, pargs);
    let target_id = cx.concrete(deref_target_ty);
    cx.obligations.push(Obligation::Projection {
        target: target_id,
        self_ty: coll_id,
        trait_id: Some(dtid),
        trait_args: Vec::new(),
        assoc: String::from("Target"),
    });
    cx.solve_obligations(bc.sema);
    cx.materialize(bc.sema, coll_id, span)
}

/// Solve `<container_ty as Index<idx_ty>>::Output` (using a fresh index var when
/// `idx_ty` is not provided).
pub(in crate::rust::sema) fn solve_index_output_ty(
    bc: &mut BodyChecker<'_>,
    container_ty: TypeId,
    idx_ty: Option<TypeId>,
    span: Span,
) -> Option<TypeId> {
    let idx_tid = bc.sema.core_trait_id("ops", "Index")?;
    let mut cx = InferCx::new();
    let self_id = cx.concrete(container_ty);
    let idx_id = idx_ty
        .map(|t| cx.concrete(t))
        .unwrap_or_else(|| cx.fresh_ty_var());
    let out_var = cx.fresh_ty_var();
    cx.obligations.push(Obligation::Projection {
        target: out_var,
        self_ty: self_id,
        trait_id: Some(idx_tid),
        trait_args: vec![InferArg::Type(idx_id)],
        assoc: String::from("Output"),
    });
    cx.solve_obligations(bc.sema);
    cx.materialize(bc.sema, out_var, span)
}

/// Given an argument expression `&iter.collect::<Coll<...>>()` (or `iter.collect::<Coll<...>>()`),
/// solve `Coll<?...>: FromIterator<item_ty>` and unify either `Coll<?...>` or its `Deref::Target`
/// against `param_te` (under `decl_generics`), populating `inf_types` / `inf_consts`.
#[allow(clippy::too_many_arguments)]
pub(in crate::rust::sema) fn solve_collect_arg_against_param_te(
    bc: &mut BodyChecker<'_>,
    raw_gid: GenericTypeId,
    pargs: &[GenericArg],
    item_ty: TypeId,
    param_te: &TypeExpr,
    decl_generics: &[GenericParam],
    tpl_mod: usize,
    self_ty: Option<TypeId>,
    inf_types: &mut alloc::collections::BTreeMap<String, TypeId>,
    inf_consts: &mut alloc::collections::BTreeMap<String, (i128, TypeId)>,
    span: Span,
) {
    let Some(fi_tid) = bc.sema.core_trait_id("iter", "FromIterator") else {
        return;
    };
    let mut cx = InferCx::new();
    let coll_id = lower_adt_with_args(&mut cx, bc, raw_gid, pargs);
    let item_id = cx.concrete(item_ty);
    cx.obligations.push(Obligation::Trait(TraitPredicate {
        self_ty: coll_id,
        trait_id: fi_tid,
        args: vec![InferArg::Type(item_id)],
        assoc_eqs: Vec::new(),
    }));
    cx.solve_obligations(bc.sema);

    let mut p_subst = InferSubst::default();
    let mut gp_vars: Vec<(String, InferTyId)> = Vec::new();
    let mut cp_vars: Vec<(String, super::InferConst)> = Vec::new();
    for gp in decl_generics {
        match gp {
            GenericParam::Type(tp) => {
                let v = inf_types
                    .get(&tp.name)
                    .map(|&t| cx.concrete(t))
                    .unwrap_or_else(|| cx.fresh_ty_var());
                p_subst.types.insert(tp.name.clone(), v);
                gp_vars.push((tp.name.clone(), v));
            }
            GenericParam::Const(cp) => {
                let c = inf_consts
                    .get(&cp.name)
                    .map(|&(v, _)| super::InferConst::Concrete(v))
                    .unwrap_or_else(|| cx.fresh_const_var());
                p_subst.consts.insert(cp.name.clone(), c);
                cp_vars.push((cp.name.clone(), c));
            }
        }
    }
    let self_inf = self_ty.map(|st| cx.concrete(st));
    let p_id = cx.lower_type_expr(bc.sema, param_te, tpl_mod, self_inf, &p_subst);
    let snap = cx.snapshot();
    if cx.unify(bc.sema, coll_id, p_id).is_err() {
        cx.rollback(snap);
        if let Some(dtid) = bc.sema.core_trait_id("ops", "Deref") {
            let deref_target = cx.fresh_ty_var();
            cx.obligations.push(Obligation::Projection {
                target: deref_target,
                self_ty: coll_id,
                trait_id: Some(dtid),
                trait_args: Vec::new(),
                assoc: String::from("Target"),
            });
            cx.solve_obligations(bc.sema);
            let _ = cx.unify(bc.sema, deref_target, p_id);
        }
    }
    cx.solve_obligations(bc.sema);
    for (name, var) in gp_vars {
        if !inf_types.contains_key(&name)
            && let Some(ct) = cx.materialize(bc.sema, var, span)
        {
            inf_types.insert(name, ct);
        }
    }
    for (name, cvar) in cp_vars {
        if !inf_consts.contains_key(&name)
            && let super::InferConst::Concrete(v) = cx.resolve_const(cvar)
        {
            inf_consts.insert(name, (v, crate::rust::types::TY_USIZE));
        }
    }
}
